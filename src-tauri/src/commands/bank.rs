// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::books::csv_style;
use super::save_as;
use crate::core::bank as statements;
use crate::core::pdf;
use crate::db::bank::{BankView, Booking};
use crate::db::closing::Closing;
use crate::db::handover::Handover;
use crate::db::receipts;
use crate::db::received::read_checked;
use crate::error::{AppError, Res, fail};
use crate::state::AppState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, State};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Unsorted {
    pub name: String,
    pub why: String,
}

/// What a pile of files turned out to be.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Sorted {
    pub files: u32,
    pub statements: u32,
    /// New movements, and those that were here already.
    pub movements: u32,
    pub known: u32,
    pub invoices: u32,
    pub receipts: u32,
    /// Files that are kept already.
    pub again: u32,
    pub left_out: Vec<Unsorted>,
    /// The only e-invoice, to open it right away.
    pub opened: String,
    pub stopped: bool,
}

#[derive(Clone, Debug, Serialize)]
struct Progress<'a> {
    done: usize,
    total: usize,
    name: &'a str,
}

static STOP: AtomicBool = AtomicBool::new(false);
const MOST_FILES: usize = 1000;

fn collect(p: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if out.len() >= MOST_FILES {
        return;
    }
    // Links could lead anywhere, so they are not followed.
    let Ok(meta) = std::fs::symlink_metadata(p) else {
        out.push(p.into());
        return;
    };
    if meta.is_dir() {
        if depth == 0 {
            return;
        }
        let mut inside: Vec<PathBuf> = std::fs::read_dir(p)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        inside.sort();
        for i in inside {
            let hidden = i.file_name().is_some_and(|n| {
                ["desktop.ini", "thumbs.db", ".ds_store"]
                    .contains(&n.to_string_lossy().to_lowercase().as_str())
            });
            if !hidden {
                collect(&i, depth - 1, out);
            }
        }
    } else {
        out.push(p.into());
    }
}

fn sort_one(s: &AppState, name: &str, path: &Path, out: &mut Sorted) -> Res<()> {
    let bytes = read_checked(path)?;
    if bytes.is_empty() {
        return fail("The file is empty.");
    }
    let is_pdf = bytes.starts_with(b"%PDF");
    if !is_pdf && receipts::mime(&bytes).is_none() && statements::looks_like(&bytes) {
        let list = s.store().add_statements(name, &bytes)?;
        out.statements += 1;
        out.movements += list.iter().map(|x| x.added).sum::<u32>();
        out.known += list.iter().map(|x| x.known).sum::<u32>();
        return Ok(());
    }
    let text = bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<')
        || bytes.starts_with(b"\xef\xbb\xbf<")
        || bytes.starts_with(b"\xff\xfe<");
    if text || (is_pdf && matches!(pdf::extract_xml(&bytes), Ok(Some(_)))) {
        let r = s.store().receive(name, &bytes)?;
        out.invoices += 1;
        out.opened = r.received.id;
        return Ok(());
    }
    if receipts::mime(&bytes).is_none() {
        return fail(if bytes.starts_with(b"PK") {
            "This zip holds no bank statement. Unpack it and drop the files inside."
        } else {
            "Not a bank statement, e-invoice, PDF or picture."
        });
    }
    if s.store().has_receipt(&bytes)? {
        out.again += 1;
        return Ok(());
    }
    // Reading takes a moment, so the books are not held meanwhile.
    let text = crate::ocr::text_of(&bytes);
    match s.store().take_receipt(name, &bytes, text.as_deref())? {
        Some(_) => out.receipts += 1,
        None => out.again += 1,
    }
    Ok(())
}

fn sort_all(app: &AppHandle, s: &AppState, paths: &[PathBuf]) -> Res<Sorted> {
    STOP.store(false, Ordering::Relaxed);
    let mut files = vec![];
    for p in paths {
        collect(p, 4, &mut files);
    }
    let mut out = Sorted {
        files: files.len() as u32,
        ..Sorted::default()
    };
    if files.len() >= MOST_FILES {
        return fail(
            "That is more than 1,000 files at once. Add them in smaller lots, such as one month at a time.",
        );
    }
    for (i, f) in files.iter().enumerate() {
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if STOP.load(Ordering::Relaxed) {
            out.stopped = true;
            break;
        }
        let _ = app.emit(
            "sorting",
            Progress {
                done: i,
                total: files.len(),
                name: &name,
            },
        );
        if let Err(AppError { message }) = sort_one(s, &name, f, &mut out) {
            out.left_out.push(Unsorted { name, why: message });
        }
    }
    let _ = app.emit(
        "sorting",
        Progress {
            done: files.len(),
            total: files.len(),
            name: "",
        },
    );
    if out.invoices != 1 || out.files != 1 {
        out.opened.clear();
    }
    Ok(out)
}

/// Files and folders dropped on the window, in any mix.
#[tauri::command]
pub async fn sort_files(app: AppHandle, s: State<'_, AppState>, paths: Vec<String>) -> Res<Sorted> {
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    sort_all(&app, &s, &paths)
}

#[tauri::command]
pub async fn choose_files(app: AppHandle, s: State<'_, AppState>) -> Res<Option<Sorted>> {
    let paths = s.desk.pick_many(
        "Add statements, e-invoices and receipts",
        "Statements, e-invoices, receipts",
        &[
            "xml", "csv", "sta", "mt940", "txt", "zip", "c53", "c52", "pdf", "png", "jpg", "jpeg",
        ],
    );
    if paths.is_empty() {
        return Ok(None);
    }
    sort_all(&app, &s, &paths).map(Some)
}

#[tauri::command]
pub async fn stop_sorting() -> Res<()> {
    STOP.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub async fn bank(s: State<'_, AppState>) -> Res<BankView> {
    s.store().bank()
}

#[tauri::command]
pub async fn book_movement(s: State<'_, AppState>, id: String, booking: Booking) -> Res<()> {
    s.store().book(&id, booking)
}

#[tauri::command]
pub async fn book_sure(s: State<'_, AppState>) -> Res<Vec<String>> {
    s.store().book_sure()
}

#[tauri::command]
pub async fn unbook(s: State<'_, AppState>, ids: Vec<String>) -> Res<()> {
    s.store().unbook(&ids)
}

#[tauri::command]
pub async fn remove_statement(s: State<'_, AppState>, id: String) -> Res<Vec<String>> {
    s.store().remove_statement(&id)
}

#[tauri::command]
pub async fn restore_records(s: State<'_, AppState>, ids: Vec<String>) -> Res<()> {
    s.store().restore_records(&ids)
}

/// Receipts in the tray, with the expense each one probably belongs to.
#[tauri::command]
pub async fn waiting(s: State<'_, AppState>) -> Res<Vec<receipts::Waiting>> {
    s.store().waiting_with_expense()
}

#[tauri::command]
pub async fn attach_receipt(s: State<'_, AppState>, id: String, expense_id: String) -> Res<()> {
    s.store().attach(&id, &expense_id)
}

#[tauri::command]
pub async fn detach_receipt(s: State<'_, AppState>, id: String) -> Res<()> {
    s.store().detach(&id)
}

#[tauri::command]
pub async fn closing(s: State<'_, AppState>, period: String) -> Res<Closing> {
    s.store().closing(&period)
}

#[tauri::command]
pub async fn mark_filed(s: State<'_, AppState>, period: String, on: bool) -> Res<()> {
    s.store().mark_filed(&period, on)
}

#[tauri::command]
pub async fn hand_over(s: State<'_, AppState>, period: String) -> Res<Option<Handover>> {
    crate::db::closing::span(&period)?;
    let Some(to) = s
        .desk
        .pick_save(&format!("Billwright {period} for the adviser.zip"))
    else {
        return Ok(None);
    };
    let st = s.store();
    let csv = csv_style(&st.profile()?);
    let h = st.hand_over(&period, &to, csv)?;
    *HANDED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(to);
    Ok(Some(h))
}

/// The last folder made. The page can ask to show this file and no other.
static HANDED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[tauri::command]
pub async fn show_handed(s: State<'_, AppState>) -> Res<()> {
    let p = HANDED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    p.map_or(Ok(()), |p| s.desk.reveal(&p))
}

#[tauri::command]
pub async fn vat_pdf(s: State<'_, AppState>, period: String) -> Res<Option<String>> {
    let bytes = {
        let st = s.store();
        let csv = csv_style(&st.profile()?);
        st.vat_pdf(&period, csv.continental)?
    };
    save_as(&s, &format!("Overview {period}.pdf"), &bytes)
}
