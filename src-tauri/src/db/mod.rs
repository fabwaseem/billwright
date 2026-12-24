// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! One workspace: a SQLite database and the files that belong to it.

pub mod backup;
pub mod bank;
pub mod closing;
pub mod documents;
pub mod handover;
pub mod receipts;
pub mod received;
pub mod records;
pub mod sample;
#[cfg(test)]
mod tests;
pub mod types;

use crate::core::chain::{self, Entry, Facts};
use crate::error::{AppError, Res, fail};
use jiff::ZonedDateTime;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use types::{Problem, Profile, Verification};

const MIGRATIONS: &[&str] = &[include_str!("schema.sql")];
pub const DB_FILE: &str = "billwright.db";

pub struct Store {
    pub conn: Connection,
    pub dir: PathBuf,
}

pub fn today() -> Date {
    ZonedDateTime::now().date()
}
pub fn now() -> String {
    jiff::Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

pub fn is_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Store {
    pub fn open(dir: &Path) -> Res<Self> {
        std::fs::create_dir_all(dir.join("files"))?;
        let conn = Connection::open(dir.join(DB_FILE))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.busy_timeout(std::time::Duration::from_secs(4))?;
        let done: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if done > MIGRATIONS.len() as i64 {
            return fail(
                "This data was written by a newer version of Billwright. Install the latest version to open it.",
            );
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(done as usize) {
            conn.execute_batch(&format!(
                "BEGIN;{sql};PRAGMA user_version={};COMMIT;",
                i + 1
            ))?;
        }
        let s = Self {
            conn,
            dir: dir.into(),
        };
        s.sweep()?;
        Ok(s)
    }

    /// Deleted things can be brought back for 30 days.
    fn sweep(&self) -> Res<()> {
        let limit = "strftime('%Y-%m-%dT%H:%M:%SZ','now','-30 days')";
        self.conn.execute_batch(&format!(
            "DELETE FROM records WHERE deleted_at < {limit};
             DELETE FROM documents WHERE deleted_at < {limit} AND state = 'draft' AND number = '';"
        ))?;
        Ok(())
    }

    pub fn profile(&self) -> Res<Profile> {
        let v: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key='profile'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(match v {
            Some(v) => serde_json::from_str(&v)?,
            None => Profile::default(),
        })
    }

    pub fn save_profile(&self, p: &Profile) -> Res<()> {
        for pattern in [
            &p.numbering.invoice,
            &p.numbering.credit_note,
            &p.numbering.quote,
        ] {
            crate::core::number::check(pattern)?;
        }
        let hex = p
            .accent
            .strip_prefix('#')
            .is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if !hex {
            return fail("The accent colour must look like #6B1E28.");
        }
        if !p.logo.is_empty() && !is_sha(&p.logo) {
            return fail("The logo could not be found. Choose it again.");
        }
        self.conn.execute(
            "INSERT INTO settings VALUES('profile',?1) ON CONFLICT(key) DO UPDATE SET value=?1",
            [serde_json::to_string(p)?],
        )?;
        Ok(())
    }

    // ---- files -----------------------------------------------------------

    pub fn file_path(&self, sha: &str) -> PathBuf {
        self.dir.join("files").join(sha)
    }

    /// Store bytes under their own hash. Writing the same bytes twice keeps one copy.
    pub fn put_file(&self, name: &str, mime: &str, bytes: &[u8]) -> Res<String> {
        let sha = chain::sha(bytes);
        let path = self.file_path(&sha);
        if std::fs::read(&path).is_ok_and(|b| b == bytes) {
            // Already there and intact.
        } else {
            let mut t = tempfile::NamedTempFile::new_in(self.dir.join("files"))?;
            std::io::Write::write_all(&mut t, bytes)?;
            t.as_file().sync_all()?;
            t.persist(&path).map_err(|e| AppError::from(e.error))?;
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO files VALUES(?1,?2,?3,?4)",
            params![sha, name, mime, bytes.len() as i64],
        )?;
        Ok(sha)
    }

    pub fn get_file(&self, sha: &str) -> Res<(String, String, Vec<u8>)> {
        if !is_sha(sha) {
            return fail("That file is not known to Billwright.");
        }
        let meta: Option<(String, String)> = self
            .conn
            .query_row("SELECT name,mime FROM files WHERE sha=?1", [sha], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let Some((name, mime)) = meta else {
            return fail("That file is not known to Billwright.");
        };
        let bytes = std::fs::read(self.file_path(sha))?;
        if chain::sha(&bytes) != sha {
            return fail(format!(
                "The stored file {name} was changed or damaged outside Billwright. Restore it from a backup."
            ));
        }
        Ok((name, mime, bytes))
    }

    // ---- logbook ---------------------------------------------------------

    pub fn log_entries(&self) -> Res<Vec<Entry>> {
        let mut q = self
            .conn
            .prepare("SELECT seq,at,event,subject,facts,prev,hash FROM log ORDER BY seq")?;
        let rows = q.query_map([], |r| {
            Ok((
                r.get::<_, String>(4)?,
                Entry {
                    seq: r.get(0)?,
                    at: r.get(1)?,
                    event: r.get(2)?,
                    subject: r.get(3)?,
                    facts: Facts::new(),
                    prev: r.get(5)?,
                    hash: r.get(6)?,
                },
            ))
        })?;
        let mut out = vec![];
        for r in rows {
            let (facts, mut e) = r?;
            // Unreadable facts fail verification instead of hiding the log.
            e.facts = serde_json::from_str(&facts)
                .unwrap_or_else(|_| Facts::from([("unreadable".into(), facts)]));
            out.push(e);
        }
        Ok(out)
    }

    pub fn log(&self, event: &str, subject: &str, facts: Facts) -> Res<()> {
        let last = self
            .conn
            .query_row(
                "SELECT seq,hash FROM log ORDER BY seq DESC LIMIT 1",
                [],
                |r| {
                    Ok(Entry {
                        seq: r.get(0)?,
                        hash: r.get(1)?,
                        at: String::new(),
                        event: String::new(),
                        subject: String::new(),
                        facts: Facts::new(),
                        prev: String::new(),
                    })
                },
            )
            .optional()?;
        let e = chain::seal(last.as_ref(), &now(), event, subject, facts);
        self.conn.execute(
            "INSERT INTO log VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                e.seq,
                e.at,
                e.event,
                e.subject,
                serde_json::to_string(&e.facts)?,
                e.prev,
                e.hash
            ],
        )?;
        Ok(())
    }

    /// Check the chain, every locked document against its entry, every stored file, and
    /// that no number is missing.
    pub fn verify(&self) -> Res<Verification> {
        let entries = self.log_entries()?;
        let mut problems = vec![];
        if let Err((seq, why)) = chain::verify(&entries) {
            problems.push(Problem {
                subject: format!("Logbook entry {seq}"),
                text: format!("{why}."),
            });
        }
        let mut files = 0;
        let mut documents = 0;
        let mut logged = std::collections::HashSet::new();
        for e in entries.iter().filter(|e| e.event == "issued") {
            documents += 1;
            logged.insert(e.subject.clone());
            let mut say = |text: &str| {
                problems.push(Problem {
                    subject: e.subject.clone(),
                    text: text.into(),
                })
            };
            let row: Option<(String, String, String, String)> = self
                .conn
                .query_row(
                    "SELECT body,gross,pdf_sha,xml_sha FROM documents WHERE number=?1 AND state='issued'",
                    [&e.subject],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let fact = |k: &str| e.facts.get(k).map(String::as_str).unwrap_or_default();
            let Some((body, gross, pdf, xml)) = row else {
                say("The logbook says this was issued, but the document is gone.");
                continue;
            };
            if chain::sha(body.as_bytes()) != fact("content") {
                say("The content differs from what was issued.");
            }
            if gross != fact("gross") {
                say("The total in the ledger differs from what was issued.");
            }
            for (have, want, what) in [(&pdf, fact("pdf"), "PDF"), (&xml, fact("xml"), "XML")] {
                if have != want {
                    say(&format!(
                        "The {what} on record is not the one that was issued."
                    ));
                } else if !want.is_empty() {
                    files += 1;
                    match std::fs::read(self.file_path(want)) {
                        Ok(b) if chain::sha(&b) == want => {}
                        Ok(_) => say(&format!("The stored {what} was changed.")),
                        Err(_) => say(&format!("The stored {what} is missing.")),
                    }
                }
            }
        }
        let mut q = self
            .conn
            .prepare("SELECT number FROM documents WHERE state='issued' ORDER BY number")?;
        for n in q.query_map([], |r| r.get::<_, String>(0))? {
            let n = n?;
            if !logged.contains(&n) {
                problems.push(Problem {
                    subject: n,
                    text: "This document has no logbook entry.".into(),
                });
            }
        }
        let mut q = self.conn.prepare("SELECT name,first,last FROM series")?;
        let series = q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for s in series {
            let (name, first, last) = s?;
            for n in first..=last {
                let no = crate::core::number::number(&name, n);
                let there: bool = self.conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM documents WHERE number=?1)",
                    [&no],
                    |r| r.get(0),
                )?;
                if !there {
                    problems.push(Problem {
                        subject: no,
                        text: "This number was given out, but no document carries it.".into(),
                    });
                }
            }
        }
        problems.dedup();
        Ok(Verification {
            entries: entries.len() as u32,
            documents,
            files,
            problems,
            fingerprint: entries.last().map(|e| e.hash.clone()).unwrap_or_default(),
        })
    }
}
