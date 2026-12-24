// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Pure invoicing logic. Nothing here knows about Tauri, SQLite or the screen.

pub mod bank;
pub mod books;
pub mod chain;
pub mod derive;
pub mod doc;
pub mod einvoice;
pub mod epc;
pub mod iban;
pub mod mail;
pub mod money;
pub mod number;
pub mod pdf;
pub mod people;
pub mod receipt;
pub mod recurring;
pub mod rewrite;
pub mod vat;
pub mod wording;
