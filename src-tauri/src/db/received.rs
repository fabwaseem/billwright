// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! E-invoices other people sent.

use super::types::{Received, ReceivedView};
use super::{Store, new_id, now};
use crate::core::chain::sha;
use crate::core::einvoice::{read, rules};
use crate::core::pdf;
use crate::error::{Res, fail};
use rusqlite::{OptionalExtension, params};
use std::path::Path;

pub const LARGEST: u64 = 40 * 1024 * 1024;

/// XML as text, whatever encoding it declares.
fn decode(bytes: &[u8]) -> Res<String> {
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return Ok(enc.decode(bytes).0.into_owned());
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(s.to_owned());
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).into_owned();
    let label = head
        .split("encoding=")
        .nth(1)
        .and_then(|s| s.get(1..))
        .and_then(|s| s.split(['"', '\'']).next());
    match label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())) {
        Some(e) if !e.decode_without_bom_handling(bytes).1 => {
            Ok(e.decode_without_bom_handling(bytes).0.into_owned())
        }
        _ => fail("The text encoding of this file is damaged. Ask the sender for a new copy."),
    }
}

pub fn read_checked(path: &Path) -> Res<Vec<u8>> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return fail("That is a folder. Choose a file.");
    }
    if meta.len() > LARGEST {
        return fail("That file is larger than 40 MB. Choose a smaller one.");
    }
    Ok(std::fs::read(path)?)
}

impl Store {
    pub fn received(&self) -> Res<Vec<ReceivedView>> {
        let mut q = self
            .conn
            .prepare("SELECT data FROM records WHERE kind='received' AND deleted_at IS NULL")?;
        let mut out = vec![];
        for r in q.query_map([], |r| r.get::<_, String>(0))? {
            out.push(view(serde_json::from_str(&r?)?));
        }
        out.sort_by(|a, b| b.received.added_at.cmp(&a.received.added_at));
        Ok(out)
    }

    pub fn put_received(&self, r: &Received) -> Res<()> {
        self.conn.execute(
            "INSERT INTO records(id,kind,data,updated_at) VALUES(?1,'received',?2,?3)
             ON CONFLICT(id) DO UPDATE SET data=?2,updated_at=?3",
            params![r.id, serde_json::to_string(r)?, now()],
        )?;
        Ok(())
    }

    /// Read, check and keep one file. The same file twice gives the first record back.
    pub fn receive(&self, name: &str, bytes: &[u8]) -> Res<ReceivedView> {
        let file = sha(bytes);
        let known: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT id,data FROM records WHERE kind='received' AND json_extract(data,'$.file')=?1",
                [&file],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((id, data)) = known {
            self.restore_record(&id)?;
            return Ok(view(serde_json::from_str(&data)?));
        }
        let is_pdf = bytes.starts_with(b"%PDF")
            || bytes
                .get(..1024.min(bytes.len()))
                .is_some_and(|h| h.windows(5).any(|w| w == b"%PDF-"));
        let xml = if is_pdf {
            match pdf::extract_xml(bytes)? {
                Some((_, x)) => x,
                None => {
                    return fail(
                        "This PDF has no e-invoice data inside. It is an ordinary PDF. You can still keep it as a receipt under Expenses.",
                    );
                }
            }
        } else {
            bytes.to_vec()
        };
        let invoice = read::parse(&decode(&xml)?)?;
        let tx = self.conn.unchecked_transaction()?;
        let mime = if is_pdf {
            "application/pdf"
        } else {
            "application/xml"
        };
        self.put_file(name, mime, bytes)?;
        let xml_sha = if is_pdf {
            self.put_file(&format!("{name}.xml"), "application/xml", &xml)?
        } else {
            file.clone()
        };
        let r = Received {
            id: new_id(),
            file_name: name.chars().take(200).collect(),
            added_at: now(),
            file,
            xml: xml_sha,
            is_pdf,
            invoice,
            expense_id: String::new(),
        };
        self.put_received(&r)?;
        tx.commit()?;
        Ok(view(r))
    }
}

fn view(received: Received) -> ReceivedView {
    ReceivedView {
        report: rules::validate(&received.invoice, false),
        received,
    }
}
