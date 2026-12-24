// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Thin layer between the window and the rest. No rules live here.
pub mod app;
pub mod bank;
pub mod books;
pub mod documents;
pub mod people;
pub mod received;
pub mod records;

use crate::error::Res;
use crate::state::AppState;
use serde::Serialize;

/// A PDF ready to look at through the `bw:` protocol.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub token: String,
    pub pages: u32,
    pub name: String,
}

pub fn view(s: &AppState, name: String, pdf: Vec<u8>) -> Res<View> {
    let (token, pages) = s.show(pdf)?;
    Ok(View { token, pages, name })
}

/// Ask where to save, then write. `None` when the user cancelled.
pub fn save_as(s: &AppState, name: &str, bytes: &[u8]) -> Res<Option<String>> {
    let Some(path) = s.desk.pick_save(name) else {
        return Ok(None);
    };
    std::fs::write(&path, bytes)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}
