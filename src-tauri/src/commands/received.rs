// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::{View, view};
use crate::core::mail::{self, Mail};
use crate::db::received::read_checked;
use crate::db::types::{Received, ReceivedView};
use crate::error::{Res, fail};
use crate::state::AppState;
use std::path::Path;
use tauri::State;

#[tauri::command]
pub async fn received(s: State<'_, AppState>) -> Res<Vec<ReceivedView>> {
    let st = s.store();
    let mut all = st.received()?;
    for r in &mut all {
        if !r.received.expense_id.is_empty()
            && st
                .one::<crate::core::books::Expense>(&r.received.expense_id)?
                .is_none()
        {
            r.received.expense_id.clear();
        }
    }
    Ok(all)
}

fn take(s: &AppState, p: &Path) -> Res<ReceivedView> {
    let known = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["xml", "pdf"].contains(&e.to_lowercase().as_str()));
    if !known {
        return fail("An e-invoice is an XML or PDF file. Choose one of those.");
    }
    let bytes = read_checked(p)?;
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    s.store().receive(&name, &bytes)
}

#[tauri::command]
pub async fn choose_received(s: State<'_, AppState>) -> Res<Option<ReceivedView>> {
    match s
        .desk
        .pick_open("Open an e-invoice", "E-invoices", &["xml", "pdf"])
    {
        Some(p) => take(&s, &p).map(Some),
        None => Ok(None),
    }
}

/// A file dropped on the window.
#[tauri::command]
pub async fn drop_received(s: State<'_, AppState>, path: String) -> Res<ReceivedView> {
    take(&s, Path::new(&path))
}

fn find(s: &AppState, id: &str) -> Res<Received> {
    s.store()
        .one(id)?
        .ok_or_else(|| "That e-invoice no longer exists.".into())
}

#[tauri::command]
pub async fn received_pdf(s: State<'_, AppState>, id: String) -> Res<View> {
    let r = find(&s, &id)?;
    if !r.is_pdf {
        return fail("This e-invoice came as XML only, so it has no PDF page.");
    }
    let (name, _, bytes) = s.store().get_file(&r.file)?;
    view(&s, name, bytes)
}

#[tauri::command]
pub async fn received_xml(s: State<'_, AppState>, id: String) -> Res<String> {
    let r = find(&s, &id)?;
    let mut text = String::from_utf8_lossy(&s.store().get_file(&r.xml)?.2).into_owned();
    // Enough to look at; the full file can always be saved.
    if text.len() > 400_000 {
        let cut = (0..=400_000)
            .rev()
            .find(|i| text.is_char_boundary(*i))
            .unwrap_or(0);
        text.truncate(cut);
        text.push_str("\n… The rest is in the saved file.");
    }
    Ok(text)
}

#[tauri::command]
pub async fn received_mail(s: State<'_, AppState>, id: String) -> Res<Mail> {
    let r = find(&s, &id)?;
    let report = crate::core::einvoice::rules::validate(&r.invoice, false);
    let to = r
        .invoice
        .seller
        .as_ref()
        .and_then(|p| p.contact.as_ref()?.email.clone())
        .unwrap_or_default();
    let me = s.store().profile()?.seller.name;
    Ok(mail::problems(
        &to,
        r.invoice.number.as_deref().unwrap_or(&r.file_name),
        &report.findings,
        &me,
    ))
}

#[tauri::command]
pub async fn open_received_mail(s: State<'_, AppState>, mail: Mail) -> Res<()> {
    s.desk.open_url(&mail::mailto(&mail)?)
}

#[derive(Clone, Debug, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Rewritten {
    pub id: String,
    pub lines: u32,
    /// What could not be carried over as it was.
    pub look: Vec<String>,
}

/// One's own faulty e-invoice as a new draft.
#[tauri::command]
pub async fn rewrite_received(s: State<'_, AppState>, id: String) -> Res<Rewritten> {
    use crate::core::bank::fold;
    use crate::core::doc::{DocKind, Document};
    use crate::db::types::Client;
    let r = find(&s, &id)?;
    let st = s.store();
    let p = st.profile()?;
    let base = Document {
        kind: DocKind::Invoice,
        language: p.language,
        template: p.template,
        currency: p.currency.clone(),
        treatment: p.treatment,
        skonto_days: p.skonto_days,
        skonto_percent: p.skonto_percent,
        ..Document::default()
    };
    let (mut d, look) = crate::core::rewrite::rewrite(&r.invoice, base)?;
    // A client who is here already is better known than the faulty file.
    let client = st.all::<Client>()?.into_iter().find(|c| {
        (!d.buyer.vat_id.is_empty() && c.party.vat_id == d.buyer.vat_id)
            || (!d.buyer.name.is_empty() && fold(&c.party.name) == fold(&d.buyer.name))
    });
    let mut format = p.format;
    if let Some(c) = &client {
        d.buyer = c.party.clone();
        d.language = c.language;
        if d.buyer_reference.is_empty() {
            d.buyer_reference.clone_from(&c.buyer_reference);
        }
        format = c.format;
    } else if !r.is_pdf {
        format = crate::db::types::Format::XrechnungCii;
    }
    let lines = d.lines.len() as u32;
    let id = st.new_draft(d, &client.map(|c| c.id).unwrap_or_default(), format, "")?;
    Ok(Rewritten { id, lines, look })
}
