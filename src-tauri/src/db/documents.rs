// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Drafts, issuing, quotes, payments and the ledger.

use super::types::{Client, Format, Full, Letter, Profile, Row, Status};
use super::{Store, new_id, now, today};
use crate::core::books::{Booked, Method, Payment};
use crate::core::chain::{Facts, sha};
use crate::core::derive::{self, Share};
use crate::core::doc::{DocKind, Document, Line, Totals, totals};
use crate::core::einvoice::rules::{Report, validate};
use crate::core::einvoice::{Profile as Level, Syntax, cii, from_document, read, ubl};
use crate::core::money::{Dec, amount};
use crate::core::pdf::{self, Attachment, Level as PdfLevel, Look, Render};
use crate::core::{number, wording};
use crate::error::{Res, fail};
use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{OptionalExtension, params};
use rust_decimal::Decimal;
use std::collections::HashMap;

struct Raw {
    row: Row,
    state: String,
    gross: Decimal,
}

const COLUMNS: &str = "id,kind,state,number,client_id,client,subject,issue_date,due_date,currency,gross,home_gross,source_id,updated_at";

fn raw(r: &rusqlite::Row) -> rusqlite::Result<Raw> {
    let dec = |s: String| Dec(crate::core::money::parse(&s).unwrap_or_default());
    let kind: String = r.get(1)?;
    let gross = dec(r.get(10)?);
    Ok(Raw {
        state: r.get(2)?,
        gross: gross.0,
        row: Row {
            id: r.get(0)?,
            kind: DocKind::parse(&kind).unwrap_or_default(),
            status: Status::Draft,
            number: r.get(3)?,
            client_id: r.get(4)?,
            client: r.get(5)?,
            subject: r.get(6)?,
            issue_date: r.get(7)?,
            due_date: r.get(8)?,
            currency: r.get(9)?,
            gross,
            home_gross: dec(r.get(11)?),
            open: Dec::default(),
            days_late: 0,
            reminders: 0,
            sent: false,
            source_id: r.get(12)?,
            updated_at: r.get(13)?,
        },
    })
}

impl Store {
    // ---- the ledger ------------------------------------------------------

    pub fn rows(&self) -> Res<Vec<Row>> {
        let mut q = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM documents WHERE deleted_at IS NULL"
        ))?;
        let mut all = vec![];
        for r in q.query_map([], raw)? {
            all.push(r?);
        }
        let mut paid: HashMap<String, Decimal> = HashMap::new();
        let mut q = self
            .conn
            .prepare("SELECT document_id,amount FROM payments")?;
        for r in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, a) = r?;
            *paid.entry(id).or_default() += crate::core::money::parse(&a).unwrap_or_default();
        }
        let mut credited: HashMap<String, Decimal> = HashMap::new();
        for r in all
            .iter()
            .filter(|r| r.row.kind == DocKind::CreditNote && r.state == "issued")
        {
            *credited.entry(r.row.source_id.clone()).or_default() += r.gross;
        }
        // What the client has paid beyond what they still owed after credit notes.
        let mut over: HashMap<String, Decimal> = HashMap::new();
        for r in &all {
            if let Some(c) = credited.get(&r.row.id) {
                let x = paid.get(&r.row.id).copied().unwrap_or_default() + c - r.gross;
                if x > Decimal::ZERO {
                    over.insert(r.row.id.clone(), x);
                }
            }
        }
        let mut letters: HashMap<String, u8> = HashMap::new();
        let mut q = self
            .conn
            .prepare("SELECT document_id,max(level) FROM letters GROUP BY document_id")?;
        for r in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u8>(1)?)))? {
            let (id, l) = r?;
            letters.insert(id, l);
        }
        let today = today();
        let mut out = vec![];
        for mut r in all {
            let mine = paid.get(&r.row.id).copied().unwrap_or_default();
            if let Some(l) = letters.get(&r.row.id) {
                r.row.sent = true;
                r.row.reminders = *l;
            }
            r.row.status = match (r.state.as_str(), r.row.kind) {
                ("sent", _) => Status::Sent,
                ("accepted", _) => Status::Accepted,
                ("declined", _) => Status::Declined,
                ("issued", DocKind::CreditNote) => {
                    let share = over.get_mut(&r.row.source_id).map_or(Decimal::ZERO, |x| {
                        let s = (*x).min(r.gross);
                        *x -= s;
                        s
                    });
                    r.row.open = Dec((share - mine).max(Decimal::ZERO));
                    if r.row.open.0.is_zero() {
                        Status::Settled
                    } else {
                        Status::Open
                    }
                }
                ("issued", _) => {
                    let c = credited.get(&r.row.id).copied().unwrap_or_default();
                    let open = r.gross - mine - c;
                    r.row.open = Dec(open.max(Decimal::ZERO));
                    let late = r
                        .row
                        .due_date
                        .parse::<Date>()
                        .ok()
                        .map_or(0, |d| (today - d).get_days());
                    if c >= r.gross && c > Decimal::ZERO {
                        Status::Credited
                    } else if open <= Decimal::ZERO {
                        Status::Paid
                    } else if late > 0 {
                        r.row.days_late = late;
                        Status::Overdue
                    } else {
                        Status::Open
                    }
                }
                _ => Status::Draft,
            };
            out.push(r.row);
        }
        Ok(out)
    }

    fn body(&self, id: &str) -> Res<(Document, String, Format, String)> {
        let r: Option<(String, String, String, String)> = self
            .conn
            .query_row(
                "SELECT body,state,format,client_id FROM documents WHERE id=?1 AND deleted_at IS NULL",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((b, state, f, c)) = r else {
            return fail("That document no longer exists.");
        };
        Ok((serde_json::from_str(&b)?, state, Format::parse(&f), c))
    }

    pub fn payments(&self, id: &str) -> Res<Vec<Payment>> {
        let mut q =
            self.conn.prepare("SELECT id,document_id,date,amount,method,note FROM payments WHERE document_id=?1 ORDER BY date,rowid")?;
        let rows = q.query_map([id], |r| {
            Ok(Payment {
                id: r.get(0)?,
                document_id: r.get(1)?,
                date: r.get(2)?,
                amount: Dec(crate::core::money::parse(&r.get::<_, String>(3)?).unwrap_or_default()),
                method: Method::parse(&r.get::<_, String>(4)?),
                note: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn full(&self, id: &str) -> Res<Full> {
        let (mut document, state, format, _) = self.body(id)?;
        if state == "draft" {
            self.dress(&mut document)?;
        }
        let rows = self.rows()?;
        let Some(row) = rows.iter().find(|r| r.id == id).cloned() else {
            return fail("That document no longer exists.");
        };
        let mut related: Vec<Row> = rows
            .into_iter()
            .filter(|r| {
                r.id != id
                    && (r.source_id == id
                        || r.id == row.source_id
                        || (!row.source_id.is_empty() && r.source_id == row.source_id))
            })
            .collect();
        related.sort_by(|a, b| {
            a.issue_date
                .cmp(&b.issue_date)
                .then(a.number.cmp(&b.number))
        });
        let mut q = self
            .conn
            .prepare("SELECT level,at FROM letters WHERE document_id=?1 ORDER BY id")?;
        let letters = q
            .query_map([id], |r| {
                Ok(Letter {
                    level: r.get(0)?,
                    at: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let (issued_at, body_sha) = self.conn.query_row(
            "SELECT issued_at,body_sha FROM documents WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(Full {
            totals: totals(&document),
            payments: self.payments(id)?,
            row,
            document,
            format,
            letters,
            related,
            issued_at,
            body_sha,
        })
    }

    /// Issued tax documents with their payments, for the books.
    pub fn booked(&self) -> Res<Vec<Booked>> {
        let mut by: HashMap<String, Vec<Payment>> = HashMap::new();
        let mut q = self
            .conn
            .prepare("SELECT DISTINCT document_id FROM payments")?;
        for id in q.query_map([], |r| r.get::<_, String>(0))? {
            let id = id?;
            by.insert(id.clone(), self.payments(&id)?);
        }
        let mut q = self.conn.prepare(
            "SELECT id,body FROM documents WHERE state='issued' ORDER BY issue_date,number",
        )?;
        let mut out = vec![];
        for r in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, body) = r?;
            out.push(Booked {
                doc: serde_json::from_str(&body)?,
                payments: by.remove(&id).unwrap_or_default(),
                id,
            });
        }
        Ok(out)
    }

    // ---- drafts ----------------------------------------------------------

    /// Drafts always carry the current letterhead and bank details.
    pub fn dress(&self, d: &mut Document) -> Res<Profile> {
        let p = self.profile()?;
        d.seller = p.seller.clone();
        d.bank = p.bank.clone();
        d.home_currency.clone_from(&p.currency);
        if d.currency == d.home_currency {
            d.fx_rate = Dec(Decimal::ONE);
        }
        Ok(p)
    }

    pub fn new_draft(
        &self,
        mut d: Document,
        client_id: &str,
        format: Format,
        source: &str,
    ) -> Res<String> {
        let p = self.dress(&mut d)?;
        d.number.clear();
        if d.lines.is_empty() {
            let vat_rate = p.vat_rates.first().copied().unwrap_or_default();
            d.lines.push(Line {
                id: new_id(),
                unit: "HUR".into(),
                vat_rate,
                ..Line::default()
            });
        }
        if d.issue_date.is_empty() {
            d.issue_date = today().to_string();
        }
        let client: Option<Client> = self.one(client_id)?;
        if d.due_date.is_empty()
            && d.kind != DocKind::CreditNote
            && let Ok(on) = d.issue_date.parse::<Date>()
        {
            let days = client.as_ref().map_or(p.payment_days, |c| c.payment_days);
            let days = if d.kind == DocKind::Quote { 30 } else { days };
            d.due_date = on.saturating_add((days as i32).days()).to_string();
        }
        let id = new_id();
        let at = now();
        self.conn.execute(
            "INSERT INTO documents(id,kind,state,currency,net,gross,home_gross,format,body,source_id,created_at,updated_at)
             VALUES(?1,?2,'draft','','0','0','0','','',?3,?4,?4)",
            params![id, d.kind.as_str(), source, at],
        )?;
        self.write_draft(&id, &d, client_id, format)?;
        Ok(id)
    }

    fn write_draft(&self, id: &str, d: &Document, client_id: &str, format: Format) -> Res<()> {
        let t = totals(d);
        let subject = d.lines.first().map(|l| l.name.clone()).unwrap_or_default();
        self.conn.execute(
            "UPDATE documents SET kind=?2,client_id=?3,client=?4,subject=?5,issue_date=?6,due_date=?7,currency=?8,
             net=?9,gross=?10,home_gross=?11,format=?12,body=?13,updated_at=?14 WHERE id=?1",
            params![
                id,
                d.kind.as_str(),
                client_id,
                d.buyer.name.trim(),
                subject,
                d.issue_date,
                d.due_date,
                d.currency,
                amount(t.net.0),
                amount(t.gross.0),
                amount(t.home_gross.0),
                format.as_str(),
                serde_json::to_string(d)?,
                now()
            ],
        )?;
        Ok(())
    }

    pub fn save_draft(
        &self,
        id: &str,
        mut d: Document,
        client_id: &str,
        format: Format,
    ) -> Res<()> {
        let (old, state, _, _) = self.body(id)?;
        if state != "draft" {
            return fail(if state == "issued" {
                "This document has been issued and can no longer be changed. Use a credit note to correct it."
            } else {
                "This quote has been sent. Choose Revise to change it."
            });
        }
        // Kind, number and references are set by the app, never by the page.
        d.kind = old.kind;
        d.number = old.number;
        d.preceding = old.preceding;
        self.dress(&mut d)?;
        self.write_draft(id, &d, client_id, format)
    }

    pub fn delete_draft(&self, id: &str) -> Res<()> {
        let (d, state, _, _) = self.body(id)?;
        if state == "issued" {
            return fail(
                "This document has been issued and cannot be deleted. Use a credit note to cancel it.",
            );
        }
        if !d.number.is_empty() {
            return fail(
                "This quote already has a number. Mark it as declined instead, so the numbers stay complete.",
            );
        }
        self.conn.execute(
            "UPDATE documents SET deleted_at=?2 WHERE id=?1",
            params![id, now()],
        )?;
        Ok(())
    }
    pub fn restore_draft(&self, id: &str) -> Res<()> {
        self.conn
            .execute("UPDATE documents SET deleted_at=NULL WHERE id=?1", [id])?;
        Ok(())
    }

    // ---- numbers ---------------------------------------------------------

    fn series_for(p: &Profile, kind: DocKind, date: Date) -> (String, i64) {
        let n = &p.numbering;
        let (pattern, start) = match kind {
            DocKind::Quote => (&n.quote, n.quote_start),
            DocKind::CreditNote => (&n.credit_note, n.credit_note_start),
            DocKind::Invoice | DocKind::Deposit => (&n.invoice, n.invoice_start),
        };
        (number::series(pattern, date), i64::from(start.max(1)))
    }

    /// The number the next document of this kind would get.
    pub fn peek_number(&self, kind: DocKind, date: Date) -> Res<String> {
        let (series, start) = Self::series_for(&self.profile()?, kind, date);
        let last: Option<i64> = self
            .conn
            .query_row("SELECT last FROM series WHERE name=?1", [&series], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(number::number(&series, last.map_or(start, |l| l + 1)))
    }

    /// Take the next number. Only call this inside the transaction that uses it.
    fn take_number(&self, kind: DocKind, date: Date) -> Res<String> {
        let (series, start) = Self::series_for(&self.profile()?, kind, date);
        let n: i64 = self.conn.query_row(
            "INSERT INTO series VALUES(?1,?2,?2) ON CONFLICT(name) DO UPDATE SET last=last+1 RETURNING last",
            params![series, start],
            |r| r.get(0),
        )?;
        let no = number::number(&series, n);
        let taken: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM documents WHERE number=?1)",
            [&no],
            |r| r.get(0),
        )?;
        if taken {
            return fail(format!(
                "The number {no} is already used. Change the number pattern in Settings, Numbers."
            ));
        }
        Ok(no)
    }

    // ---- issuing ---------------------------------------------------------

    pub fn look(&self, p: &Profile) -> Look {
        let logo = if p.logo.is_empty() {
            None
        } else {
            self.get_file(&p.logo).ok().map(|f| f.2)
        };
        Look {
            accent: p.accent.clone(),
            logo,
        }
    }

    /// Issue a draft: number it, make its files, lock it and write it into the logbook.
    /// Either all of that happens or none of it does.
    pub fn issue(&self, id: &str, sample: bool) -> Res<String> {
        let tx = self.conn.unchecked_transaction()?;
        let (mut d, state, format, client_id) = self.body(id)?;
        if state != "draft" {
            return fail("This document has already been issued.");
        }
        if !d.kind.is_fiscal() {
            return fail("A quote is sent, not issued.");
        }
        let p = self.dress(&mut d)?;
        let Ok(date) = d.issue_date.parse::<Date>() else {
            return fail("Set the invoice date first.");
        };
        if d.currency != d.home_currency && d.fx_rate.0 <= Decimal::ZERO {
            return fail(format!(
                "Enter the exchange rate from {} to {}.",
                d.currency, d.home_currency
            ));
        }
        let source = self.check_links(id, &d)?;
        d.number = self.take_number(d.kind, date)?;
        let report = check(&d, format);
        if let Some(f) = report
            .findings
            .iter()
            .find(|f| f.severity == crate::core::einvoice::rules::Severity::Error)
        {
            let more = if report.errors > 1 {
                format!(
                    " There are {} more problems under Checks.",
                    report.errors - 1
                )
            } else {
                String::new()
            };
            return fail(format!("{} {}{more}", f.problem, f.fix));
        }
        let (pdf, xml) = files(&d, format, &self.look(&p))?;
        let base = file_stem(&d);
        let pdf_sha = self.put_file(&format!("{base}.pdf"), "application/pdf", &pdf)?;
        let xml_sha = self.put_file(&format!("{base}.xml"), "application/xml", xml.as_bytes())?;
        self.write_draft(id, &d, &client_id, format)?;
        let body: String =
            self.conn
                .query_row("SELECT body FROM documents WHERE id=?1", [id], |r| r.get(0))?;
        let body_sha = sha(body.as_bytes());
        let gross = amount(totals(&d).gross.0);
        self.log(
            "issued",
            &d.number,
            Facts::from([
                ("kind".into(), d.kind.as_str().into()),
                ("date".into(), d.issue_date.clone()),
                ("client".into(), d.buyer.name.trim().into()),
                ("gross".into(), gross),
                ("currency".into(), d.currency.clone()),
                ("content".into(), body_sha.clone()),
                ("pdf".into(), pdf_sha.clone()),
                ("xml".into(), xml_sha.clone()),
            ]),
        )?;
        self.conn.execute(
            "UPDATE documents SET state='issued',number=?2,issued_at=?3,sample=?4,body_sha=?5,pdf_sha=?6,xml_sha=?7,source_id=?8 WHERE id=?1",
            params![id, d.number, now(), sample, body_sha, pdf_sha, xml_sha, source],
        )?;
        tx.commit()?;
        Ok(d.number)
    }

    /// Credit notes must fit their invoice, and a deposit can be deducted once only.
    fn check_links(&self, id: &str, d: &Document) -> Res<String> {
        let source: String =
            self.conn
                .query_row("SELECT source_id FROM documents WHERE id=?1", [id], |r| {
                    r.get(0)
                })?;
        if d.kind == DocKind::CreditNote {
            let Some(of) = d.preceding.first() else {
                return fail(
                    "A credit note must correct an invoice. Open the invoice and choose Credit note.",
                );
            };
            let (inv, state, _, _) = self.body(&of.document_id)?;
            if state != "issued" || inv.kind == DocKind::CreditNote {
                return fail("Only an issued invoice can be corrected with a credit note.");
            }
            let mut q = self.conn.prepare(
                "SELECT gross FROM documents WHERE source_id=?1 AND kind='creditNote' AND state='issued'",
            )?;
            let mut done = Decimal::ZERO;
            for g in q.query_map([&of.document_id], |r| r.get::<_, String>(0))? {
                done += crate::core::money::parse(&g?).unwrap_or_default();
            }
            derive::check_credit(d, &inv, done)?;
            return Ok(of.document_id.clone());
        }
        if totals(d).gross.0 < Decimal::ZERO {
            return fail("The total is below zero. Use a credit note to give money back.");
        }
        for r in &d.preceding {
            let other: Option<String> = self
                .conn
                .query_row(
                    "SELECT o.number FROM documents o, json_each(o.body,'$.preceding') p
                     WHERE o.state='issued' AND o.kind='invoice' AND json_extract(p.value,'$.documentId')=?1",
                    [&r.document_id],
                    |x| x.get(0),
                )
                .optional()?;
            if let Some(o) = other {
                return fail(format!(
                    "Deposit invoice {} was already deducted on invoice {o}. Remove its lines here.",
                    r.number
                ));
            }
        }
        Ok(source)
    }

    // ---- quotes ----------------------------------------------------------

    pub fn send_quote(&self, id: &str) -> Res<String> {
        let tx = self.conn.unchecked_transaction()?;
        let (mut d, state, format, client) = self.body(id)?;
        if d.kind != DocKind::Quote || state != "draft" {
            return fail("Only a quote that is still a draft can be sent.");
        }
        self.dress(&mut d)?;
        let Ok(date) = d.issue_date.parse::<Date>() else {
            return fail("Set the quote date first.");
        };
        if d.buyer.name.trim().is_empty() {
            return fail("Choose who the quote is for.");
        }
        if d.lines.is_empty() {
            return fail("Add at least one line to the quote.");
        }
        if d.number.is_empty() {
            d.number = self.take_number(DocKind::Quote, date)?;
        }
        self.write_draft(id, &d, &client, format)?;
        self.conn.execute(
            "UPDATE documents SET state='sent',number=?2 WHERE id=?1",
            params![id, d.number],
        )?;
        tx.commit()?;
        Ok(d.number)
    }

    /// `sent`, `accepted`, `declined`, or `draft` to revise it under the same number.
    pub fn set_quote(&self, id: &str, state: &str) -> Res<()> {
        let (d, now_is, _, _) = self.body(id)?;
        if d.kind != DocKind::Quote
            || !["draft", "sent", "accepted", "declined"].contains(&state)
            || now_is == "draft"
        {
            return fail("The quote cannot be changed that way.");
        }
        self.conn.execute(
            "UPDATE documents SET state=?2,updated_at=?3 WHERE id=?1",
            params![id, state, now()],
        )?;
        Ok(())
    }

    // ---- derived documents -----------------------------------------------

    pub fn duplicate(&self, id: &str) -> Res<String> {
        let (d, _, f, c) = self.body(id)?;
        self.new_draft(derive::duplicate(&d), &c, f, "")
    }

    pub fn invoice_from_quote(&self, id: &str) -> Res<String> {
        let (q, state, f, c) = self.quote(id)?;
        let mut deposits = vec![];
        let mut s = self.conn.prepare(
            "SELECT id,body FROM documents WHERE source_id=?1 AND kind='deposit' AND state='issued' ORDER BY number",
        )?;
        for r in s.query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (did, body) = r?;
            // A deposit that was fully credited is no longer owed or deducted.
            let credited: bool = self.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM documents c, documents d WHERE d.id=?1 AND c.source_id=?1 AND c.kind='creditNote' AND c.state='issued' AND c.gross=d.gross)",
                [&did],
                |r| r.get(0),
            )?;
            if !credited {
                deposits.push((did, serde_json::from_str(&body)?));
            }
        }
        let d = if deposits.is_empty() {
            derive::invoice_from_quote(&q)
        } else {
            derive::final_invoice(&q, &deposits)
        };
        if state == "sent" {
            self.set_quote(id, "accepted")?;
        }
        self.new_draft(d, &c, f, id)
    }

    pub fn deposit_from_quote(&self, id: &str, share: Share) -> Res<String> {
        let (q, state, f, c) = self.quote(id)?;
        let d = derive::deposit_from_quote(&q, share)?;
        if state == "sent" {
            self.set_quote(id, "accepted")?;
        }
        self.new_draft(d, &c, f, id)
    }

    fn quote(&self, id: &str) -> Res<(Document, String, Format, String)> {
        let r = self.body(id)?;
        if r.0.kind != DocKind::Quote || r.1 == "draft" {
            return fail("Send the quote first, so the invoice can refer to its number.");
        }
        Ok(r)
    }

    pub fn credit_note(&self, id: &str) -> Res<String> {
        let (d, state, f, c) = self.body(id)?;
        if state != "issued" || d.kind == DocKind::CreditNote {
            return fail("Only an issued invoice can be corrected with a credit note.");
        }
        self.new_draft(derive::credit_note(id, &d), &c, f, id)
    }

    // ---- money and mail ---------------------------------------------------

    pub fn add_payment(&self, p: Payment) -> Res<Payment> {
        let tx = self.conn.unchecked_transaction()?;
        let p = self.pay(p)?;
        tx.commit()?;
        Ok(p)
    }

    /// Record a payment inside a transaction of the caller.
    pub fn pay(&self, mut p: Payment) -> Res<Payment> {
        let row = self.full(&p.document_id)?.row;
        if !matches!(row.status, Status::Open | Status::Overdue) {
            return fail("Nothing is open on this document.");
        }
        if p.date.parse::<Date>().is_err() {
            return fail("Choose the date of the payment.");
        }
        p.amount = Dec(crate::core::money::round2(p.amount.0));
        if p.amount.0 <= Decimal::ZERO {
            return fail("Enter an amount above zero.");
        }
        if p.amount.0 > row.open.0 {
            return fail(format!(
                "Only {} {} is open. Enter that amount or less.",
                amount(row.open.0),
                row.currency
            ));
        }
        if p.id.is_empty() {
            p.id = new_id();
        }
        self.conn.execute(
            "INSERT INTO payments VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                p.id,
                p.document_id,
                p.date,
                amount(p.amount.0),
                p.method.as_str(),
                p.note
            ],
        )?;
        self.log("payment", &row.number, pay_facts(&p, &row.currency))?;
        Ok(p)
    }

    pub fn remove_payment(&self, id: &str) -> Res<()> {
        let tx = self.conn.unchecked_transaction()?;
        self.unpay(id)?;
        tx.commit()?;
        Ok(())
    }

    /// Take a payment back inside a transaction of the caller.
    pub fn unpay(&self, id: &str) -> Res<()> {
        let doc: Option<String> = self
            .conn
            .query_row("SELECT document_id FROM payments WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(doc) = doc else { return Ok(()) };
        let p = self.payments(&doc)?.into_iter().find(|p| p.id == id);
        let row = self.full(&doc)?.row;
        self.conn
            .execute("DELETE FROM payments WHERE id=?1", [id])?;
        if let Some(p) = p {
            self.log("payment removed", &row.number, pay_facts(&p, &row.currency))?;
        }
        Ok(())
    }

    pub fn note_letter(&self, id: &str, level: u8) -> Res<()> {
        self.conn.execute(
            "INSERT INTO letters(document_id,level,at) VALUES(?1,?2,?3)",
            params![id, level, now()],
        )?;
        Ok(())
    }

    // ---- files of a document ----------------------------------------------

    /// The PDF as issued, or a fresh one for drafts and quotes.
    pub fn pdf(&self, id: &str) -> Res<(String, Vec<u8>)> {
        let (mut d, state, _, _) = self.body(id)?;
        if state == "issued" {
            let s: String =
                self.conn
                    .query_row("SELECT pdf_sha FROM documents WHERE id=?1", [id], |r| {
                        r.get(0)
                    })?;
            let f = self.get_file(&s)?;
            return Ok((f.0, f.2));
        }
        let p = if state == "draft" {
            self.dress(&mut d)?
        } else {
            self.profile()?
        };
        Ok((
            format!("{}.pdf", file_stem(&d)),
            paper(&d, &self.look(&p), state == "draft")?,
        ))
    }

    /// XML of an issued document in either syntax, always from the locked content.
    pub fn xml(&self, id: &str, format: Format) -> Res<(String, String)> {
        let (d, state, f, _) = self.body(id)?;
        if state != "issued" {
            return fail(
                "Issue the invoice first. A draft has no number, so it has no e-invoice file.",
            );
        }
        if f == format {
            let s: String =
                self.conn
                    .query_row("SELECT xml_sha FROM documents WHERE id=?1", [id], |r| {
                        r.get(0)
                    })?;
            let f = self.get_file(&s)?;
            return Ok((
                f.0,
                String::from_utf8(f.2)
                    .map_err(|_| "The stored XML is damaged. Restore it from a backup.")?,
            ));
        }
        let report = check(&d, format);
        if let Some(x) = report
            .findings
            .iter()
            .find(|x| x.severity == crate::core::einvoice::rules::Severity::Error)
        {
            return fail(format!(
                "This invoice was not issued for that format and does not meet its rules. {}",
                x.problem
            ));
        }
        let tag = match format {
            Format::Hybrid => "",
            Format::XrechnungCii => "-xrechnung-cii",
            Format::XrechnungUbl => "-xrechnung-ubl",
        };
        Ok((format!("{}{tag}.xml", file_stem(&d)), xml_of(&d, format)))
    }
}

fn pay_facts(p: &Payment, currency: &str) -> Facts {
    Facts::from([
        ("date".into(), p.date.clone()),
        ("amount".into(), amount(p.amount.0)),
        ("currency".into(), currency.into()),
        ("method".into(), p.method.as_str().into()),
    ])
}

fn levels(f: Format) -> (Level, Syntax) {
    match f {
        Format::Hybrid => (Level::En16931, Syntax::Cii),
        Format::XrechnungCii => (Level::Xrechnung, Syntax::Cii),
        Format::XrechnungUbl => (Level::Xrechnung, Syntax::Ubl),
    }
}

pub fn xml_of(d: &Document, f: Format) -> String {
    let (level, syntax) = levels(f);
    let e = from_document(d, level, syntax);
    match syntax {
        Syntax::Cii => cii::write(&e),
        Syntax::Ubl => ubl::write(&e),
    }
}

/// Check what would really be sent: write the file, read it back, apply the rules.
pub fn check(d: &Document, f: Format) -> Report {
    let mut d = d.clone();
    if d.number.is_empty() {
        // The number comes at the very end; its absence is not the user's problem.
        d.number = "0".into();
    }
    let (level, syntax) = levels(f);
    let e = read::parse(&xml_of(&d, f)).unwrap_or_else(|_| from_document(&d, level, syntax));
    validate(&e, level == Level::Xrechnung)
}

fn stamp() -> (u16, u8, u8, u8, u8, u8) {
    let z = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC);
    (
        z.year().unsigned_abs(),
        z.month().unsigned_abs(),
        z.day().unsigned_abs(),
        z.hour().unsigned_abs(),
        z.minute().unsigned_abs(),
        z.second().unsigned_abs(),
    )
}

fn files(d: &Document, f: Format, look: &Look) -> Res<(Vec<u8>, String)> {
    let xml = xml_of(d, f);
    // The PDF always carries CII, whatever the separate file uses.
    let (level, inside) = match f {
        Format::Hybrid => (PdfLevel::En16931, xml.clone()),
        _ => (PdfLevel::Xrechnung, xml_of(d, Format::XrechnungCii)),
    };
    let pdf = pdf::render(&Render {
        doc: d,
        look,
        open: None,
        draft: false,
        attachment: Some(Attachment { level, xml: inside }),
        created: stamp(),
    })?;
    Ok((pdf, xml))
}

/// A PDF e-invoice as another business might send it.
pub fn paper_hybrid(d: &Document) -> Res<Vec<u8>> {
    Ok(files(
        d,
        Format::Hybrid,
        &Look {
            accent: "#2F4A3C".into(),
            logo: None,
        },
    )?
    .0)
}

/// A page without e-invoice data, for quotes and drafts.
pub fn paper(d: &Document, look: &Look, draft: bool) -> Res<Vec<u8>> {
    Ok(pdf::render(&Render {
        doc: d,
        look,
        open: None,
        draft,
        attachment: None,
        created: stamp(),
    })?)
}

/// A file name Windows accepts: `Rechnung RE-2026-0007`.
pub fn file_stem(d: &Document) -> String {
    let no = if d.number.is_empty() {
        wording::w(wording::W::Draft, d.language)
    } else {
        &d.number
    };
    let s = format!("{} {no}", wording::title(d.kind, d.language));
    let s: String = s
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    s.trim_end_matches(['.', ' ']).chars().take(100).collect()
}

/// Totals and problems for the page while it is being written.
pub fn evaluate(d: &Document, f: Format) -> (Totals, Report) {
    (totals(d), check(d, f))
}
