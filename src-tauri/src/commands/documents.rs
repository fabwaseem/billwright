// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::{View, save_as, view};
use crate::core::books::Payment;
use crate::core::derive::Share;
use crate::core::doc::{DocKind, Document, Lang, Totals};
use crate::core::einvoice::rules::Report;
use crate::core::mail::{self, Mail};
use crate::core::{epc, wording};
use crate::db::documents::evaluate as run;
use crate::db::types::{Client, Format, Full, Row, Status};
use crate::error::{Res, fail};
use crate::state::AppState;
use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;
use tauri::State;

#[tauri::command]
pub async fn ledger(s: State<'_, AppState>) -> Res<Vec<Row>> {
    s.store().rows()
}

#[tauri::command]
pub async fn document(s: State<'_, AppState>, id: String) -> Res<Full> {
    s.store().full(&id)
}

/// Everything the page shows that has to be worked out.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Evaluation {
    pub totals: Totals,
    pub report: Report,
    /// Printed reason for charging no VAT, if any part of the document needs one.
    pub reason: String,
    pub epc: Option<Code>,
    pub epc_problem: Option<String>,
    pub next_number: String,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    pub size: u32,
    /// SVG path of the dark squares.
    pub path: String,
}

#[tauri::command]
pub async fn evaluate(
    s: State<'_, AppState>,
    document: Document,
    format: Format,
) -> Res<Evaluation> {
    let mut d = document;
    let next_number = {
        let st = s.store();
        if d.number.is_empty() {
            st.dress(&mut d)?;
            d.issue_date
                .parse::<Date>()
                .ok()
                .map(|on| st.peek_number(d.kind, on))
                .transpose()?
                .unwrap_or_default()
        } else {
            String::new()
        }
    };
    let (totals, report) = run(&d, format);
    let mut shown = d.clone();
    if shown.number.is_empty() {
        shown.number.clone_from(&next_number);
    }
    let code = epc::payload(&shown, totals.gross.0);
    let epc_problem = code.as_ref().err().map(|e| (*e).to_string());
    let epc = code.ok().and_then(|t| epc::matrix(&t)).map(|(n, bits)| {
        let mut path = String::new();
        for (i, _) in bits.iter().enumerate().filter(|(_, on)| **on) {
            path.push_str(&format!("M{} {}h1v1h-1z", i % n, i / n));
        }
        Code {
            size: n as u32,
            path,
        }
    });
    let reason = if totals
        .groups
        .iter()
        .any(|g| !matches!(g.category.code(), "S" | "Z"))
    {
        wording::reason(&d)
    } else {
        String::new()
    };
    Ok(Evaluation {
        totals,
        report,
        reason,
        epc,
        epc_problem,
        next_number,
    })
}

/// Put a client on a document, with their language, currency, VAT treatment and terms.
fn seat(s: &AppState, d: &mut Document, c: &Client) -> Res<()> {
    let p = s.store().profile()?;
    d.buyer = c.party.clone();
    d.buyer_reference.clone_from(&c.buyer_reference);
    d.treatment = if p.treatment == crate::core::doc::Treatment::Domestic {
        c.treatment
    } else {
        p.treatment
    };
    let old_closing = [&p.closing_en, &p.closing_de, &p.closing_fr]
        .into_iter()
        .any(|x| *x == d.notes)
        || d.notes.is_empty();
    d.language = c.language;
    if old_closing {
        d.notes = closing(&p, d.language);
    }
    if d.currency != c.currency {
        d.currency.clone_from(&c.currency);
        d.fx_rate = if d.currency == p.currency {
            crate::core::money::Dec(1.into())
        } else {
            Default::default()
        };
    }
    if let Ok(on) = d.issue_date.parse::<Date>()
        && matches!(d.kind, DocKind::Invoice | DocKind::Deposit)
    {
        d.due_date = on
            .saturating_add((c.payment_days as i32).days())
            .to_string();
    }
    Ok(())
}

fn closing(p: &crate::db::types::Profile, l: Lang) -> String {
    match l {
        Lang::En => &p.closing_en,
        Lang::De => &p.closing_de,
        Lang::Fr => &p.closing_fr,
    }
    .clone()
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Seated {
    pub document: Document,
    pub format: Format,
}

#[tauri::command]
pub async fn with_client(
    s: State<'_, AppState>,
    document: Document,
    client_id: String,
) -> Res<Seated> {
    let Some(c) = s.store().one::<Client>(&client_id)? else {
        return fail("That client no longer exists.");
    };
    let mut d = document;
    seat(&s, &mut d, &c)?;
    Ok(Seated {
        document: d,
        format: c.format,
    })
}

#[tauri::command]
pub async fn new_document(s: State<'_, AppState>, kind: DocKind, client_id: String) -> Res<String> {
    if kind != DocKind::Quote && kind != DocKind::Invoice {
        return fail("Start a deposit from a quote and a credit note from an invoice.");
    }
    let p = s.store().profile()?;
    let mut d = Document {
        kind,
        language: p.language,
        template: p.template,
        currency: p.currency.clone(),
        treatment: p.treatment,
        issue_date: crate::db::today().to_string(),
        notes: closing(&p, p.language),
        skonto_days: p.skonto_days,
        skonto_percent: p.skonto_percent,
        ..Document::default()
    };
    if kind == DocKind::Invoice {
        d.delivery_date.clone_from(&d.issue_date);
    }
    let client: Option<Client> = s.store().one(&client_id)?;
    let format = client.as_ref().map_or(p.format, |c| c.format);
    if let Some(c) = &client {
        seat(&s, &mut d, c)?;
    }
    s.store().new_draft(d, &client_id, format, "")
}

#[tauri::command]
pub async fn save_draft(
    s: State<'_, AppState>,
    id: String,
    document: Document,
    client_id: String,
    format: Format,
) -> Res<()> {
    s.store().save_draft(&id, document, &client_id, format)
}

#[tauri::command]
pub async fn delete_draft(s: State<'_, AppState>, id: String) -> Res<()> {
    s.store().delete_draft(&id)
}
#[tauri::command]
pub async fn restore_draft(s: State<'_, AppState>, id: String) -> Res<()> {
    s.store().restore_draft(&id)
}

/// Number it, lock it and make its files. Returns the number.
#[tauri::command]
pub async fn issue(s: State<'_, AppState>, id: String) -> Res<String> {
    let sample = s.prefs().sample;
    s.store().issue(&id, sample)
}

#[tauri::command]
pub async fn send_quote(s: State<'_, AppState>, id: String) -> Res<String> {
    s.store().send_quote(&id)
}
#[tauri::command]
pub async fn set_quote(s: State<'_, AppState>, id: String, state: String) -> Res<()> {
    s.store().set_quote(&id, &state)
}
#[tauri::command]
pub async fn duplicate(s: State<'_, AppState>, id: String) -> Res<String> {
    s.store().duplicate(&id)
}
#[tauri::command]
pub async fn invoice_from_quote(s: State<'_, AppState>, id: String) -> Res<String> {
    s.store().invoice_from_quote(&id)
}
#[tauri::command]
pub async fn deposit_from_quote(s: State<'_, AppState>, id: String, share: Share) -> Res<String> {
    s.store().deposit_from_quote(&id, share)
}
#[tauri::command]
pub async fn credit_note(s: State<'_, AppState>, id: String) -> Res<String> {
    s.store().credit_note(&id)
}

#[tauri::command]
pub async fn add_payment(s: State<'_, AppState>, payment: Payment) -> Res<Payment> {
    s.store().add_payment(payment)
}
#[tauri::command]
pub async fn remove_payment(s: State<'_, AppState>, id: String) -> Res<()> {
    s.store().remove_payment(&id)
}

/// The page exactly as the client gets it.
#[tauri::command]
pub async fn proof(s: State<'_, AppState>, id: String) -> Res<View> {
    let (name, pdf) = s.store().pdf(&id)?;
    view(&s, name, pdf)
}

#[derive(Clone, Copy, Debug, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Paper {
    Pdf,
    XrechnungCii,
    XrechnungUbl,
}

#[tauri::command]
pub async fn save_document(
    s: State<'_, AppState>,
    id: String,
    paper: Paper,
) -> Res<Option<String>> {
    let (name, bytes) = {
        let st = s.store();
        match paper {
            Paper::Pdf => st.pdf(&id)?,
            Paper::XrechnungCii => st
                .xml(&id, Format::XrechnungCii)
                .map(|(n, x)| (n, x.into_bytes()))?,
            Paper::XrechnungUbl => st
                .xml(&id, Format::XrechnungUbl)
                .map(|(n, x)| (n, x.into_bytes()))?,
        }
    };
    save_as(&s, &name, &bytes)
}

/// Copies of the files to send, in a folder the user can drag them from.
fn outbox(s: &AppState, id: &str) -> Res<Vec<std::path::PathBuf>> {
    let (files, dir) = {
        let st = s.store();
        let full = st.full(id)?;
        let mut files = vec![st.pdf(id)?];
        if full.format != Format::Hybrid && full.row.kind.is_fiscal() && !full.issued_at.is_empty()
        {
            let (n, x) = st.xml(id, full.format)?;
            files.push((n, x.into_bytes()));
        }
        (files, st.dir.join("outbox"))
    };
    std::fs::create_dir_all(&dir)?;
    let mut out = vec![];
    for (name, bytes) in files {
        let p = dir.join(name);
        std::fs::write(&p, bytes)?;
        out.push(p);
    }
    Ok(out)
}

#[tauri::command]
pub async fn open_pdf(s: State<'_, AppState>, id: String) -> Res<()> {
    let files = outbox(&s, &id)?;
    files.first().map_or(Ok(()), |p| s.desk.open_path(p))
}

#[tauri::command]
pub async fn draft_mail(s: State<'_, AppState>, id: String, level: u8) -> Res<Mail> {
    let f = s.store().full(&id)?;
    if f.row.status == Status::Draft {
        return fail("Issue the document first, so the message can name its number.");
    }
    let amount = if level == 0 {
        f.totals.gross.0
    } else {
        f.row.open.0
    };
    Ok(mail::draft(
        &f.document,
        level.min(3),
        amount,
        f.row.days_late,
    ))
}

/// Hand the message to the user's mail program and show the files to attach.
#[tauri::command]
pub async fn open_mail(s: State<'_, AppState>, id: String, level: u8, mail: Mail) -> Res<()> {
    let url = mail::mailto(&mail)?;
    let files = outbox(&s, &id)?;
    s.desk.open_url(&url)?;
    s.store().note_letter(&id, level.min(3))?;
    files.first().map_or(Ok(()), |p| s.desk.reveal(p))
}
