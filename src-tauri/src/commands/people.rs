// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Clients from another program.

use crate::core::bank::fold;
use crate::core::doc::Party;
use crate::core::people;
use crate::db::received::read_checked;
use crate::db::types::Client;
use crate::error::Res;
use crate::state::AppState;
use serde::Serialize;
use std::collections::HashSet;
use tauri::State;

/// A contact from the file, and whether someone like it is here already.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub party: Party,
    pub known: bool,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct People {
    pub file_name: String,
    pub people: Vec<Person>,
}

#[tauri::command]
pub async fn choose_people(s: State<'_, AppState>) -> Res<Option<People>> {
    let Some(p) = s.desk.pick_open(
        "Choose the list from your old program",
        "CSV and vCard",
        &["csv", "txt", "vcf"],
    ) else {
        return Ok(None);
    };
    let bytes = read_checked(&p)?;
    let st = s.store();
    let home = st.profile()?.seller.address.country;
    let mut seen: HashSet<String> = HashSet::new();
    for c in st.all::<Client>()? {
        seen.extend(keys(&c.party));
    }
    let people = people::read(&bytes, &home)?
        .into_iter()
        .map(|party| {
            let k = keys(&party);
            let known = k.iter().any(|k| seen.contains(k));
            seen.extend(k);
            Person { party, known }
        })
        .collect();
    Ok(Some(People {
        file_name: p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        people,
    }))
}

/// Name with town, and VAT ID: either one makes it the same client.
fn keys(p: &Party) -> Vec<String> {
    let mut v = vec![format!("{}|{}", fold(&p.name), fold(&p.address.city))];
    if p.vat_id.len() > 6 {
        v.push(fold(&p.vat_id));
    }
    v
}

/// Returns the new records, for undo.
#[tauri::command]
pub async fn add_people(s: State<'_, AppState>, people: Vec<Party>) -> Res<Vec<String>> {
    let st = s.store();
    let p = st.profile()?;
    let tx = st.conn.unchecked_transaction()?;
    let mut ids = vec![];
    for party in people {
        let language = match party.address.country.as_str() {
            "DE" | "AT" | "LI" => crate::core::doc::Lang::De,
            "FR" => crate::core::doc::Lang::Fr,
            "" => p.language,
            _ => crate::core::doc::Lang::En,
        };
        let c = st.put(Client {
            party,
            language,
            currency: p.currency.clone(),
            treatment: p.treatment,
            format: p.format,
            payment_days: p.payment_days,
            ..Client::default()
        })?;
        ids.push(c.id);
    }
    tx.commit()?;
    Ok(ids)
}

/// Undo for a whole import.
#[tauri::command]
pub async fn delete_records(s: State<'_, AppState>, ids: Vec<String>) -> Res<()> {
    let st = s.store();
    let tx = st.conn.unchecked_transaction()?;
    for id in &ids {
        st.delete_record(id)?;
    }
    tx.commit()?;
    Ok(())
}
