// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::{View, view};
use crate::core::books::Expense;
use crate::db::records::Record;
use crate::db::types::{Client, Item, Received, Recurring};
use crate::error::{Res, fail};
use crate::state::AppState;
use serde::Serialize;
use tauri::State;

#[tauri::command]
pub async fn clients(s: State<'_, AppState>) -> Res<Vec<Client>> {
    s.store().all()
}
#[tauri::command]
pub async fn save_client(s: State<'_, AppState>, client: Client) -> Res<Client> {
    s.store().put(client)
}
#[tauri::command]
pub async fn items(s: State<'_, AppState>) -> Res<Vec<Item>> {
    s.store().all()
}
#[tauri::command]
pub async fn save_item(s: State<'_, AppState>, item: Item) -> Res<Item> {
    s.store().put(item)
}
#[tauri::command]
pub async fn recurring(s: State<'_, AppState>) -> Res<Vec<Recurring>> {
    s.store().recurring()
}
#[tauri::command]
pub async fn save_recurring(s: State<'_, AppState>, plan: Recurring) -> Res<Recurring> {
    s.store().put(plan)
}
/// Repeat an existing document. Returns the new plan, paused until the user confirms it.
#[tauri::command]
pub async fn plan_from(s: State<'_, AppState>, id: String) -> Res<Recurring> {
    let st = s.store();
    let f = st.full(&id)?;
    let mut document = crate::core::derive::duplicate(&f.document);
    document.kind = crate::core::doc::DocKind::Invoice;
    let next = crate::db::today()
        .last_of_month()
        .tomorrow()
        .unwrap_or_else(|_| crate::db::today());
    Ok(Recurring {
        name: if f.row.subject.is_empty() {
            f.row.client.clone()
        } else {
            f.row.subject.clone()
        },
        client_id: f.row.client_id,
        document,
        format: f.format,
        start: next.to_string(),
        ..Recurring::default()
    })
}
/// Make the drafts that are due. Returns how many.
#[tauri::command]
pub async fn run_recurring(s: State<'_, AppState>) -> Res<u32> {
    Ok(s.store().run_recurring()?.len() as u32)
}

#[tauri::command]
pub async fn expenses(s: State<'_, AppState>) -> Res<Vec<Expense>> {
    s.store().all()
}
#[tauri::command]
pub async fn save_expense(s: State<'_, AppState>, expense: Expense) -> Res<Expense> {
    let st = s.store();
    let e = st.put(expense)?;
    if !e.received_id.is_empty()
        && let Some(mut r) = st.one::<Received>(&e.received_id)?
    {
        r.expense_id.clone_from(&e.id);
        st.put_received(&r)?;
    }
    st.receipt_used(&e)?;
    Ok(e)
}

impl Record for Received {
    const KIND: &'static str = "received";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub file: String,
    pub name: String,
}

#[tauri::command]
pub async fn choose_receipt(s: State<'_, AppState>) -> Res<Option<Receipt>> {
    let Some(p) = s.desk.pick_open(
        "Choose a receipt",
        "Receipts",
        &["pdf", "png", "jpg", "jpeg"],
    ) else {
        return Ok(None);
    };
    let bytes = crate::db::received::read_checked(&p)?;
    let Some(mime) = crate::db::receipts::mime(&bytes) else {
        return fail("A receipt can be a PDF, PNG or JPEG. Convert the file and choose it again.");
    };
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = s.store().put_file(&name, mime, &bytes)?;
    Ok(Some(Receipt { file, name }))
}

/// `None` for a picture, which the page shows directly.
#[tauri::command]
pub async fn view_file(s: State<'_, AppState>, sha: String) -> Res<Option<View>> {
    let (name, mime, bytes) = s.store().get_file(&sha)?;
    if mime == "application/pdf" {
        view(&s, name, bytes).map(Some)
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub async fn save_file(s: State<'_, AppState>, sha: String) -> Res<Option<String>> {
    let (name, _, bytes) = s.store().get_file(&sha)?;
    super::save_as(&s, &name, &bytes)
}

#[tauri::command]
pub async fn delete_record(s: State<'_, AppState>, id: String) -> Res<()> {
    s.store().delete_record(&id)
}
#[tauri::command]
pub async fn restore_record(s: State<'_, AppState>, id: String) -> Res<()> {
    s.store().restore_record(&id)
}
