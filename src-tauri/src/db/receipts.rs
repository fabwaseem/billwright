// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Receipts that were dropped in and still wait to be booked.

use super::records::Record;
use super::{Store, now, today};
use crate::core::books::Expense;
use crate::core::chain::sha;
use crate::core::receipt::{self, Guess};
use crate::error::{Res, fail};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
#[serde(rename = "ReceiptRecord")]
pub struct Receipt {
    pub id: String,
    pub file: String,
    pub file_name: String,
    pub added_at: String,
    pub guess: Guess,
    /// False when no text could be read from it.
    pub readable: bool,
    pub expense_id: String,
}

impl Record for Receipt {
    const KIND: &'static str = "receipt";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        Ok(())
    }
}

/// A receipt in the tray and the expense it seems to prove.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub receipt: Receipt,
    /// An expense without a receipt, of the same amount and about the same day.
    pub expense_id: String,
    pub expense: String,
}

/// What a receipt may be. Told from the content, not from the name.
pub fn mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        b if b.starts_with(b"%PDF") => Some("application/pdf"),
        b if b.starts_with(b"\x89PNG") => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        _ => None,
    }
}

impl Store {
    /// Receipts not booked yet, or whose expense is gone again.
    pub fn waiting(&self) -> Res<Vec<Receipt>> {
        let known: HashSet<String> = self.all::<Expense>()?.into_iter().map(|e| e.id).collect();
        let mut all: Vec<Receipt> = self.all()?;
        all.retain(|r| r.expense_id.is_empty() || !known.contains(&r.expense_id));
        all.sort_by(|a, b| {
            a.guess
                .date
                .cmp(&b.guess.date)
                .then(a.file_name.cmp(&b.file_name))
        });
        Ok(all)
    }

    /// Whether this very file is already kept as a receipt of an expense or in the tray.
    pub fn has_receipt(&self, bytes: &[u8]) -> Res<bool> {
        let file = sha(bytes);
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM records WHERE deleted_at IS NULL AND
                 ((kind='receipt' AND json_extract(data,'$.file')=?1) OR
                  (kind='expense' AND json_extract(data,'$.receipt')=?1))",
                [file],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Keep a receipt with what its text says. `None` when it is here already.
    pub fn take_receipt(
        &self,
        name: &str,
        bytes: &[u8],
        text: Option<&str>,
    ) -> Res<Option<Receipt>> {
        let Some(mime) = mime(bytes) else {
            return fail("A receipt can be a PDF, PNG or JPEG.");
        };
        if self.has_receipt(bytes)? {
            return Ok(None);
        }
        let suppliers: HashSet<String> = self
            .all::<Expense>()?
            .into_iter()
            .map(|e| e.supplier)
            .collect();
        let suppliers: Vec<String> = suppliers.into_iter().collect();
        let own = self.profile()?.seller.name;
        let tx = self.conn.unchecked_transaction()?;
        let file = self.put_file(name, mime, bytes)?;
        let r = self.put(Receipt {
            file,
            file_name: name.chars().take(200).collect(),
            added_at: now(),
            guess: text.map_or_else(Guess::default, |t| {
                receipt::read(t, &own, &suppliers, today())
            }),
            readable: text.is_some(),
            ..Receipt::default()
        })?;
        tx.commit()?;
        Ok(Some(r))
    }

    pub fn waiting_with_expense(&self) -> Res<Vec<Waiting>> {
        let mut bare: Vec<Expense> = self.all()?;
        bare.retain(|e| e.receipt.is_empty() && e.received_id.is_empty());
        let near = |a: &str, b: &str| {
            a.parse::<jiff::civil::Date>()
                .ok()
                .zip(b.parse::<jiff::civil::Date>().ok())
                .is_some_and(|(a, b)| (a - b).get_days().abs() <= 60)
        };
        Ok(self
            .waiting()?
            .into_iter()
            .map(|r| {
                let mut hits = bare.iter().filter(|e| {
                    e.net.0 + e.vat.0 == r.guess.gross.0
                        && (r.guess.date.is_empty() || near(&e.date, &r.guess.date))
                });
                let one = hits.next().filter(|_| hits.next().is_none());
                Waiting {
                    expense_id: one.map(|e| e.id.clone()).unwrap_or_default(),
                    expense: one.map(|e| e.supplier.clone()).unwrap_or_default(),
                    receipt: r,
                }
            })
            .collect())
    }

    /// Put a receipt from the tray on an expense that has none.
    pub fn attach(&self, id: &str, expense_id: &str) -> Res<()> {
        let (Some(mut r), Some(mut e)) =
            (self.one::<Receipt>(id)?, self.one::<Expense>(expense_id)?)
        else {
            return fail("The receipt or the expense is no longer here.");
        };
        if !e.receipt.is_empty() {
            return fail("That expense has a receipt already. Open it to replace the receipt.");
        }
        let tx = self.conn.unchecked_transaction()?;
        e.receipt.clone_from(&r.file);
        e.receipt_name.clone_from(&r.file_name);
        // The bank's words give way to the invoice number.
        if e.reference.is_empty() {
            e.reference.clone_from(&r.guess.reference);
        }
        r.expense_id.clone_from(&e.id);
        self.put(e)?;
        self.put(r)?;
        tx.commit()?;
        Ok(())
    }

    /// Back into the tray.
    pub fn detach(&self, id: &str) -> Res<()> {
        let Some(mut r) = self.one::<Receipt>(id)? else {
            return Ok(());
        };
        let tx = self.conn.unchecked_transaction()?;
        if let Some(mut e) = self.one::<Expense>(&r.expense_id)?
            && e.receipt == r.file
        {
            e.receipt.clear();
            e.receipt_name.clear();
            self.put(e)?;
        }
        r.expense_id.clear();
        self.put(r)?;
        tx.commit()?;
        Ok(())
    }

    /// A receipt opened from the tray was saved with its expense.
    pub fn receipt_used(&self, e: &Expense) -> Res<()> {
        if e.receipt.is_empty() {
            return Ok(());
        }
        for mut r in self.waiting()?.into_iter().filter(|r| r.file == e.receipt) {
            r.expense_id.clone_from(&e.id);
            self.put(r)?;
        }
        Ok(())
    }
}
