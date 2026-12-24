// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! One zip with everything: readable by people, and enough for Billwright to start again from.

use super::{DB_FILE, Store};
use crate::core::books::{Csv, Expense, documents_csv, expenses_csv, payments_csv};
use crate::error::{AppError, Res, fail};
use std::io::{Read, Write};
use std::path::{Component, Path};
use zip::write::SimpleFileOptions;

const README: &str = "Everything Billwright keeps for you.\r\n\r\n\
billwright.db   the database (SQLite)\r\n\
files/          every issued PDF and XML, received invoice, receipt and logo, named by SHA-256\r\n\
invoices/       your issued documents under readable names\r\n\
csv/            documents, payments and expenses for a spreadsheet\r\n\
logbook.json    the hash-chained log\r\n\r\n\
To go back to this state, use Settings, Data, Restore in Billwright.\r\n";

fn bad(e: impl std::fmt::Display) -> AppError {
    tracing::error!("zip: {e}");
    AppError::new(
        "The backup file could not be written or read. Check the drive and choose another place, then try again.",
    )
}

impl Store {
    pub fn export_all(&self, to: &Path, csv: Csv) -> Res<()> {
        let dir = to.parent().ok_or("Choose a folder to save to.")?;
        let tmp = tempfile::NamedTempFile::new_in(dir)?;
        let mut z = zip::ZipWriter::new(tmp);
        let o = SimpleFileOptions::default();
        let mut add = |name: &str, bytes: &[u8]| -> Res<()> {
            z.start_file(name, o).map_err(bad)?;
            z.write_all(bytes)?;
            Ok(())
        };
        add("README.txt", README.as_bytes())?;
        // A consistent copy, even while the write-ahead log holds newer pages.
        let copy = tempfile::tempdir()?;
        let db = copy.path().join(DB_FILE);
        self.conn
            .execute("VACUUM INTO ?1", [db.to_string_lossy()])?;
        add(DB_FILE, &std::fs::read(&db)?)?;
        let mut q = self.conn.prepare("SELECT sha FROM files")?;
        for sha in q.query_map([], |r| r.get::<_, String>(0))? {
            let sha = sha?;
            // A damaged file is still the user's; Verify reports it.
            if let Ok(b) = std::fs::read(self.file_path(&sha)) {
                add(&format!("files/{sha}"), &b)?;
            }
        }
        let mut q = self.conn.prepare(
            "SELECT f.name,f.sha FROM documents d JOIN files f ON f.sha IN (d.pdf_sha,d.xml_sha) WHERE d.state='issued'",
        )?;
        for r in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (name, sha) = r?;
            if let Ok(b) = std::fs::read(self.file_path(&sha)) {
                add(&format!("invoices/{name}"), &b)?;
            }
        }
        let docs = self.booked()?;
        add("csv/documents.csv", &documents_csv(&docs, csv)?)?;
        add("csv/payments.csv", &payments_csv(&docs, csv)?)?;
        add(
            "csv/expenses.csv",
            &expenses_csv(&self.all::<Expense>()?, &self.profile()?.currency, csv)?,
        )?;
        add(
            "logbook.json",
            &serde_json::to_vec_pretty(&self.log_entries()?)?,
        )?;
        let tmp = z.finish().map_err(bad)?;
        tmp.as_file().sync_all()?;
        tmp.persist(to).map_err(|e| AppError::from(e.error))?;
        Ok(())
    }
}

/// Unpack a backup next to the live data and prove it opens before it replaces anything.
pub fn unpack(zip: &Path, into: &Path) -> Res<()> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip)?).map_err(|_| {
        AppError::new(
            "That is not a Billwright backup. Choose a zip file made with Export everything.",
        )
    })?;
    if z.by_name(DB_FILE).is_err() {
        return fail(
            "That zip holds no Billwright data. Choose a zip file made with Export everything.",
        );
    }
    std::fs::create_dir_all(into.join("files"))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(bad)?;
        let name = f.name().map_err(bad)?.into_owned();
        let wanted = name == DB_FILE || name.strip_prefix("files/").is_some_and(super::is_sha);
        let plain = Path::new(&name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !wanted || !plain {
            continue;
        }
        let mut b = vec![];
        f.by_ref().take(2 << 30).read_to_end(&mut b)?;
        std::fs::write(into.join(&name), b)?;
    }
    let s = Store::open(into)?;
    let ok: String = s
        .conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if ok != "ok" {
        return fail("The database in this backup is damaged. Try an older backup.");
    }
    s.profile()?;
    s.rows()?;
    s.log_entries()?;
    Ok(())
}
