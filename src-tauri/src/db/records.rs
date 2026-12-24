// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Clients, items, expenses and recurring plans.

use super::types::{Client, Item, Recurring};
use super::{Store, new_id, now, today};
use crate::core::books::Expense;
use crate::core::doc::totals;
use crate::core::recurring::{nth, period};
use crate::error::{Res, fail};
use jiff::civil::Date;
use rusqlite::{OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

/// A record kept as one JSON body.
pub trait Record: Serialize + DeserializeOwned + Clone {
    const KIND: &'static str;
    fn id(&mut self) -> &mut String;
    /// Refuse what later screens could not handle.
    fn check(&self) -> Res<()>;
}

impl Record for Client {
    const KIND: &'static str = "client";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        if self.party.name.trim().is_empty() {
            return fail("Give the client a name.");
        }
        if self.payment_days > 365 {
            return fail("The payment term can be at most 365 days.");
        }
        Ok(())
    }
}
impl Record for Item {
    const KIND: &'static str = "item";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        if self.name.trim().is_empty() {
            return fail("Give the item a name.");
        }
        Ok(())
    }
}
impl Record for Expense {
    const KIND: &'static str = "expense";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        if self.date.parse::<Date>().is_err() {
            return fail("Give the expense a date.");
        }
        if self.supplier.trim().is_empty() {
            return fail("Enter who was paid.");
        }
        Ok(())
    }
}
impl Record for Recurring {
    const KIND: &'static str = "recurring";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        if self.name.trim().is_empty() {
            return fail("Give the recurring invoice a name.");
        }
        if self.start.parse::<Date>().is_err() {
            return fail("Choose when the first period starts.");
        }
        if !self.until.is_empty() && self.until.parse::<Date>().is_err() {
            return fail("The end date is not a date.");
        }
        if self.document.lines.is_empty() {
            return fail("Add at least one line to repeat.");
        }
        Ok(())
    }
}

impl Store {
    pub fn all<T: Record>(&self) -> Res<Vec<T>> {
        let mut q = self
            .conn
            .prepare("SELECT data FROM records WHERE kind=?1 AND deleted_at IS NULL")?;
        let mut out = vec![];
        for r in q.query_map([T::KIND], |r| r.get::<_, String>(0))? {
            out.push(serde_json::from_str(&r?)?);
        }
        Ok(out)
    }

    pub fn one<T: Record>(&self, id: &str) -> Res<Option<T>> {
        let v: Option<String> = self
            .conn
            .query_row(
                "SELECT data FROM records WHERE id=?1 AND kind=?2 AND deleted_at IS NULL",
                [id, T::KIND],
                |r| r.get(0),
            )
            .optional()?;
        Ok(v.map(|v| serde_json::from_str(&v)).transpose()?)
    }

    pub fn put<T: Record>(&self, mut v: T) -> Res<T> {
        v.check()?;
        if v.id().is_empty() {
            *v.id() = new_id();
        }
        let data = serde_json::to_string(&v)?;
        self.conn.execute(
            "INSERT INTO records(id,kind,data,updated_at) VALUES(?1,?2,?3,?4)
             ON CONFLICT(id) DO UPDATE SET data=?3, updated_at=?4, deleted_at=NULL WHERE kind=?2",
            params![v.id().clone(), T::KIND, data, now()],
        )?;
        Ok(v)
    }

    /// Delete with a way back: `restore` undoes it.
    pub fn delete_record(&self, id: &str) -> Res<()> {
        self.conn.execute(
            "UPDATE records SET deleted_at=?2 WHERE id=?1",
            params![id, now()],
        )?;
        Ok(())
    }
    pub fn restore_record(&self, id: &str) -> Res<()> {
        self.conn
            .execute("UPDATE records SET deleted_at=NULL WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn recurring(&self) -> Res<Vec<Recurring>> {
        let mut all: Vec<Recurring> = self.all()?;
        for r in &mut all {
            r.next = next_run(r).map(|d| d.to_string()).unwrap_or_default();
        }
        Ok(all)
    }

    /// Make the drafts that have fallen due. Nothing is issued: the user looks first.
    pub fn run_recurring(&self) -> Res<Vec<String>> {
        let today = today();
        let mut made = vec![];
        for mut r in self.all::<Recurring>()? {
            // A long absence yields the missed drafts, but never an endless pile.
            for _ in 0..24 {
                let Some(due) = next_run(&r).filter(|d| *d <= today) else {
                    break;
                };
                let tx = self.conn.unchecked_transaction()?;
                let mut doc = r.document.clone();
                doc.number.clear();
                if let Some((a, z)) = r
                    .start
                    .parse()
                    .ok()
                    .and_then(|s| period(s, r.every, r.runs))
                {
                    doc.period_start = a.to_string();
                    doc.period_end = z.to_string();
                    doc.delivery_date.clear();
                }
                doc.issue_date = due.max(today).to_string();
                doc.due_date.clear();
                let id = self.new_draft(doc, &r.client_id, r.format, "")?;
                r.runs += 1;
                self.put(r.clone())?;
                tx.commit()?;
                made.push(id);
            }
        }
        Ok(made)
    }

    /// Names of clients that would lose their link, for the delete question.
    pub fn client_in_use(&self, id: &str) -> Res<u32> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM documents WHERE client_id=?1 AND deleted_at IS NULL",
            [id],
            |r| r.get(0),
        )?)
    }
}

fn next_run(r: &Recurring) -> Option<Date> {
    if r.paused || totals(&r.document).lines.is_empty() {
        return None;
    }
    let next = nth(r.start.parse().ok()?, r.every, r.runs)?;
    match r.until.parse::<Date>() {
        Ok(end) if next > end => None,
        _ => Some(next),
    }
}
