// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Bank statements as banks really export them, turned into one kind of line.

mod camt;
mod csv;
pub mod matching;
mod mt940;
#[cfg(test)]
mod tests;

use super::iban;
use super::money::Dec;
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::io::Read;

/// One movement on an account. Money in is positive.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
#[serde(rename = "BankEntry")]
pub struct Entry {
    pub date: String,
    pub value_date: String,
    pub amount: Dec,
    pub currency: String,
    /// Who paid or was paid.
    pub name: String,
    pub iban: String,
    pub purpose: String,
    /// End-to-end reference, when the payer gave one.
    pub reference: String,
}

/// A row of the file that is not a movement, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub place: String,
    pub why: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Statement {
    /// What the file is, in words: "CAMT", "MT940" or "CSV".
    pub format: &'static str,
    pub account: String,
    pub currency: String,
    pub opening: Option<Decimal>,
    pub closing: Option<Decimal>,
    pub entries: Vec<Entry>,
    pub skipped: Vec<Skipped>,
}

impl Statement {
    pub fn span(&self) -> Option<(&str, &str)> {
        let d = |e: &'_ Entry| e.date.clone();
        let a = self.entries.iter().min_by_key(|e| d(e))?;
        let b = self.entries.iter().max_by_key(|e| d(e))?;
        Some((&a.date, &b.date))
    }
    /// `None` when the file does not say both balances.
    pub fn adds_up(&self) -> Option<bool> {
        let sum: Decimal = self.entries.iter().map(|e| e.amount.0).sum();
        Some(self.opening? + sum == self.closing?)
    }
}

/// Bounds for files from outside.
const MAX_ENTRIES: usize = 100_000;
const MAX_UNPACKED: u64 = 120 * 1024 * 1024;

pub const NOT_A_STATEMENT: &str = "This is not a bank statement Billwright can read. Download it from your bank again as CAMT (XML), MT940 or CSV.";

fn text(bytes: &[u8]) -> String {
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return enc.decode(bytes).0.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}

/// Whether the bytes look like a statement at all, without reading all of it.
pub fn looks_like(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"PK\x03\x04") {
        return zip::ZipArchive::new(std::io::Cursor::new(bytes)).is_ok_and(|z| {
            z.file_names().any(|n| {
                n.is_ok_and(|n| {
                    let n = n.to_lowercase();
                    [".xml", ".sta", ".csv", ".txt", ".camt", ".c53", ".c52"]
                        .iter()
                        .any(|e| n.ends_with(e))
                })
            })
        });
    }
    let head = text(&bytes[..bytes.len().min(4096)]);
    if head.trim_start().starts_with('<') {
        return head.contains("camt.05") || head.contains("BkToCstmr");
    }
    if mt940::looks_like(&head) {
        return true;
    }
    !bytes[..bytes.len().min(4096)].contains(&0) && csv::looks_like(&text(bytes))
}

/// Read every statement in a file. German banks often pack one CAMT file per day into a zip.
pub fn read(bytes: &[u8]) -> Result<Vec<Statement>, String> {
    let mut out = vec![];
    if bytes.starts_with(b"PK\x03\x04") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|_| "This zip file is damaged. Download it again.".to_string())?;
        let mut left = MAX_UNPACKED;
        if z.len() > 2000 {
            return Err("This zip holds more than 2,000 files. Choose a shorter period.".into());
        }
        for i in 0..z.len() {
            let mut f = z
                .by_index(i)
                .map_err(|_| "This zip file is damaged or has a password. Unpack it and choose the files inside.".to_string())?;
            if f.is_dir() {
                continue;
            }
            let mut b = vec![];
            f.by_ref()
                .take(left + 1)
                .read_to_end(&mut b)
                .map_err(|_| "This zip file is damaged. Download it again.".to_string())?;
            if b.len() as u64 > left {
                return Err("This zip is too large once unpacked. Choose a shorter period.".into());
            }
            left -= b.len() as u64;
            // A PDF beside the data, or a zip in a zip, is left alone.
            if b.starts_with(b"%PDF") || b.starts_with(b"PK\x03\x04") {
                continue;
            }
            out.extend(one(&b)?);
        }
    } else {
        out = one(bytes)?;
    }
    if out.is_empty() {
        return Err(NOT_A_STATEMENT.into());
    }
    if out.iter().map(|s| s.entries.len()).sum::<usize>() > MAX_ENTRIES {
        return Err("This file holds more than 100,000 movements. Choose a shorter period.".into());
    }
    Ok(out)
}

fn one(bytes: &[u8]) -> Result<Vec<Statement>, String> {
    let t = text(bytes);
    if t.trim_start().starts_with('<') {
        return camt::read(&t);
    }
    if mt940::looks_like(&t) {
        return mt940::read(&t);
    }
    csv::read(&t).map(|s| vec![s])
}

/// Letters and digits only, upper case, umlauts written out: how two spellings compare.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'ä' | 'Ä' | 'æ' | 'Æ' => out.push_str("AE"),
            'ö' | 'Ö' | 'ø' | 'Ø' | 'œ' | 'Œ' => out.push_str("OE"),
            'ü' | 'Ü' => out.push_str("UE"),
            'ß' => out.push_str("SS"),
            'à'..='å' | 'À'..='Å' => out.push('A'),
            'è'..='ë' | 'È'..='Ë' => out.push('E'),
            'ì'..='ï' | 'Ì'..='Ï' => out.push('I'),
            'ò'..='õ' | 'Ò'..='Õ' => out.push('O'),
            'ù'..='û' | 'Ù'..='Û' => out.push('U'),
            'ç' | 'Ç' => out.push('C'),
            'ñ' | 'Ñ' => out.push('N'),
            c if c.is_alphanumeric() => out.extend(c.to_uppercase()),
            _ => {}
        }
    }
    out
}

/// Runs of spaces become one, control characters go.
fn squeeze(s: &str) -> String {
    s.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// German banks write `EREF+… MREF+… SVWZ+…` into one field. Returns the text meant for
/// people and the end-to-end reference.
fn sepa_fields(s: &str) -> (String, String) {
    const KEYS: [&str; 12] = [
        "EREF+", "KREF+", "MREF+", "CRED+", "DEBT+", "COAM+", "OAMT+", "SVWZ+", "ABWA+", "ABWE+",
        "IBAN+", "BIC+",
    ];
    let mut at: Vec<(usize, &str)> = KEYS
        .iter()
        .flat_map(|k| s.match_indices(k).map(move |(i, _)| (i, *k)))
        .collect();
    if at.is_empty() {
        return (squeeze(s), String::new());
    }
    at.sort();
    let mut purpose = s[..at[0].0].to_owned();
    let mut reference = String::new();
    for (n, (i, k)) in at.iter().enumerate() {
        let end = at.get(n + 1).map_or(s.len(), |x| x.0);
        let v = &s[i + k.len()..end];
        match *k {
            "SVWZ+" => purpose = v.to_owned(),
            "EREF+" => reference = squeeze(v),
            _ => {}
        }
    }
    (squeeze(&purpose), real_reference(&reference))
}

/// Banks fill the field with a phrase when the payer left it empty.
fn real_reference(s: &str) -> String {
    let s = squeeze(s);
    if ["NOTPROVIDED", "NICHTANGEGEBEN", "NOTAVAILABLE", "NONREF"].contains(&fold(&s).as_str()) {
        String::new()
    } else {
        s
    }
}

impl Entry {
    fn tidy(mut self) -> Self {
        self.name = clip(&squeeze(&self.name), 140);
        self.purpose = clip(&squeeze(&self.purpose), 600);
        self.reference = clip(&real_reference(&self.reference), 80);
        self.iban = iban::clean(&self.iban);
        if self.iban.len() > 34 || !self.iban.is_ascii() {
            self.iban.clear();
        }
        self.currency = self.currency.trim().to_uppercase();
        if self.currency.len() != 3 {
            self.currency = "EUR".into();
        }
        if self.value_date.is_empty() {
            self.value_date.clone_from(&self.date);
        }
        self
    }
}

fn ymd(y: i16, m: i8, d: i8) -> Option<Date> {
    Date::new(y, m, d)
        .ok()
        .filter(|d| (1990..=2100).contains(&d.year()))
}
