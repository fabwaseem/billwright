// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use crate::core::chain::Entry;
use crate::core::doc::Lang;
use crate::core::wording::words as all_words;
use crate::db::types::{Profile, Verification};
use crate::db::{backup, now};
use crate::error::{Res, fail};
use crate::state::{AppState, Prefs, Theme};
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    pub prefs: Prefs,
    pub profile: Profile,
    pub data_dir: String,
    pub version: String,
    /// Drafts the recurring plans made just now.
    pub made: u32,
}

/// Set once the page has asked for its first data.
pub static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
pub async fn boot(s: State<'_, AppState>) -> Res<Boot> {
    STARTED.store(true, std::sync::atomic::Ordering::Relaxed);
    let made = s.store().run_recurring()?.len() as u32;
    let profile = s.store().profile()?;
    Ok(Boot {
        prefs: s.prefs(),
        profile,
        data_dir: s.root.to_string_lossy().into_owned(),
        version: env!("CARGO_PKG_VERSION").into(),
        made,
    })
}

/// The printed words in all three document languages.
#[tauri::command]
pub async fn words() -> Res<HashMap<String, HashMap<String, String>>> {
    Ok([("en", Lang::En), ("de", Lang::De), ("fr", Lang::Fr)]
        .into_iter()
        .map(|(k, l)| (k.into(), all_words(l)))
        .collect())
}

#[tauri::command]
pub async fn set_theme(s: State<'_, AppState>, theme: Theme) -> Res<()> {
    s.edit_prefs(|p| p.theme = theme).map(drop)
}

#[tauri::command]
pub async fn set_view(s: State<'_, AppState>, key: String, value: String) -> Res<()> {
    if key.len() > 60 || value.len() > 2000 {
        return fail("That view setting is too large.");
    }
    s.edit_prefs(|p| drop(p.view.insert(key, value))).map(drop)
}

#[tauri::command]
pub async fn open_workspace(s: State<'_, AppState>, sample: bool) -> Res<()> {
    s.open_workspace(sample)
}

#[tauri::command]
pub async fn reset_sample(s: State<'_, AppState>) -> Res<()> {
    s.reset_sample()
}

#[tauri::command]
pub async fn save_profile(s: State<'_, AppState>, profile: Profile) -> Res<()> {
    s.store().save_profile(&profile)
}

/// Pick a logo. Returns its key, or nothing when cancelled.
#[tauri::command]
pub async fn choose_logo(s: State<'_, AppState>) -> Res<Option<String>> {
    let Some(p) = s
        .desk
        .pick_open("Choose your logo", "Pictures", &["png", "jpg", "jpeg"])
    else {
        return Ok(None);
    };
    let bytes = crate::db::received::read_checked(&p)?;
    if bytes.len() > 4 << 20 {
        return fail("The logo is larger than 4 MB. Save a smaller copy and choose that.");
    }
    let bad = "That picture could not be read. Save it as PNG or JPEG and try again.";
    let kind = image::guess_format(&bytes).map_err(|_| bad)?;
    if !matches!(kind, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
        return fail(bad);
    }
    let (w, h) = image::ImageReader::with_format(std::io::Cursor::new(&bytes), kind)
        .into_dimensions()
        .map_err(|_| bad)?;
    if w > 6000 || h > 6000 {
        return fail("The logo is larger than 6000 pixels. Save a smaller copy and choose that.");
    }
    let logo = crate::core::pdf::tidy_logo(&bytes).ok_or(bad)?;
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    s.store().put_file(&name, "image/png", &logo).map(Some)
}

#[tauri::command]
pub async fn open_website(s: State<'_, AppState>) -> Res<()> {
    s.desk.open_url("https://fabwaseem.com/")
}

#[tauri::command]
pub async fn open_source(s: State<'_, AppState>) -> Res<()> {
    s.desk.open_url("https://github.com/fabwaseem/billwright")
}

/// Billwright's own licence, or those of the software and fonts inside it. Both are installed beside it.
#[tauri::command]
pub async fn open_legal(app: tauri::AppHandle, s: State<'_, AppState>, own: bool) -> Res<()> {
    use tauri::Manager;
    let name = if own {
        "LICENSE.txt"
    } else {
        "THIRD-PARTY-NOTICES.txt"
    };
    let file = app
        .path()
        .resource_dir()
        .map(|d| d.join(name))
        .ok()
        .filter(|f| f.is_file())
        .ok_or(
            "The file is missing. Installing Billwright again brings it back. Your books are safe.",
        )?;
    s.desk.open_path(&file)
}

#[tauri::command]
pub async fn open_data_folder(s: State<'_, AppState>) -> Res<()> {
    s.desk.open_path(&s.root)
}

#[tauri::command]
pub async fn export_all(s: State<'_, AppState>) -> Res<Option<String>> {
    let name = format!(
        "Billwright {}{}.zip",
        if s.prefs().sample { "sample " } else { "" },
        crate::db::today()
    );
    let Some(path) = s.desk.pick_save(&name) else {
        return Ok(None);
    };
    let st = s.store();
    st.export_all(&path, super::books::csv_style(&st.profile()?))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Replace the open books with a backup. The current ones stay in the data folder.
#[tauri::command]
pub async fn restore_all(s: State<'_, AppState>) -> Res<bool> {
    let Some(zip) = s
        .desk
        .pick_open("Choose a Billwright backup", "Backup", &["zip"])
    else {
        return Ok(false);
    };
    let name = format!(
        "restored-{}",
        now().replace([':', 'Z'], "").replace('T', "-")
    );
    let into = s.root.join(&name);
    if let Err(e) = backup::unpack(&zip, &into) {
        // Only ever removes the folder made two lines above.
        let _ = std::fs::remove_dir_all(&into);
        return Err(e);
    }
    s.adopt(name)?;
    Ok(true)
}

#[tauri::command]
pub async fn logbook(s: State<'_, AppState>) -> Res<Vec<Entry>> {
    s.store().log_entries()
}

#[tauri::command]
pub async fn verify(s: State<'_, AppState>) -> Res<Verification> {
    s.store().verify()
}
