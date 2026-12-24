// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Bank movements: brought in once, explained by documents, and put back when asked.

use super::receipts::Receipt;
use super::records::Record;
use super::types::{Received, Status};
use super::{Store, new_id, now};
use crate::core::bank::matching::Recorded;
use crate::core::bank::matching::{
    Action, Cost, CostKind, Habit, Known, Movement, Owed, Suggestion, suggest,
};
use crate::core::bank::{self, Entry, Skipped, fold};
use crate::core::books::{Expense, Method, Payment, Purchase};
use crate::core::chain::{Facts, sha};
use crate::core::doc::DocKind;
use crate::core::money::{Dec, parse, percent_of, round2};
use crate::core::vat::EU;
use crate::error::{Res, fail};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{HashMap, HashSet};

/// What explains a movement, or a part of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Part {
    /// Payment on this document, or empty for an expense.
    pub document_id: String,
    /// The payment or the expense.
    pub id: String,
    /// The discount booked with the payment.
    pub discount_id: String,
    /// Invoice number or supplier.
    pub label: String,
    /// In the currency of the account, never negative.
    pub amount: Dec,
    /// The payment or expense was made from this movement, so undoing removes it.
    pub made: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct BankLine {
    pub id: String,
    pub statement_id: String,
    pub account: String,
    pub place: u32,
    pub entry: Entry,
    pub parts: Vec<Part>,
    /// Why no document belongs to it.
    pub aside: String,
}

impl BankLine {
    /// Signed amount that nothing explains yet.
    pub fn rest(&self) -> Decimal {
        let a = self.entry.amount.0;
        let used: Decimal = self.parts.iter().map(|p| p.amount.0).sum();
        if a.is_sign_negative() {
            a + used
        } else {
            a - used
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct StatementFile {
    pub id: String,
    pub file: String,
    pub file_name: String,
    pub format: String,
    pub account: String,
    pub currency: String,
    pub from: String,
    pub to: String,
    pub added_at: String,
    pub opening: Option<Dec>,
    pub closing: Option<Dec>,
    /// Opening balance and movements give the closing balance. Unknown without balances.
    pub adds_up: Option<bool>,
    pub added: u32,
    /// Movements that were here already from another file.
    pub known: u32,
    pub skipped: Vec<Skipped>,
}

impl Record for BankLine {
    const KIND: &'static str = "bankLine";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        Ok(())
    }
}
impl Record for StatementFile {
    const KIND: &'static str = "statement";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LineState {
    Open,
    Booked,
    Aside,
}

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankRow {
    pub line: BankLine,
    pub state: LineState,
    pub rest: Dec,
    pub suggestion: Option<Suggestion>,
}

/// Days between two statements whose balances do not meet.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub after: String,
    pub before: String,
    pub account: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BankView {
    pub rows: Vec<BankRow>,
    pub statements: Vec<StatementFile>,
    /// Holes between one statement and the next.
    pub gaps: Vec<Gap>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShareIn {
    pub document_id: String,
    pub amount: Dec,
    pub discount: Dec,
}

/// What the user says a movement is.
#[derive(Clone, Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Booking {
    /// Take the suggestion.
    Suggested,
    Payments {
        shares: Vec<ShareIn>,
    },
    /// Link a payment that was recorded by hand.
    Recorded {
        id: String,
    },
    Expense {
        id: String,
    },
    Received {
        id: String,
    },
    Receipt {
        id: String,
    },
    New {
        expense: Box<Expense>,
    },
    Aside {
        reason: String,
    },
}

struct Desk {
    rows: HashMap<String, super::types::Row>,
    /// Payments typed in by hand that no movement has yet, with their documents.
    recorded: HashMap<String, (Recorded, String)>,
    /// Payments and expenses that belong to a movement.
    taken: HashSet<String>,
}

/// Kept in one place so that booking and suggesting never disagree.
type Seen = HashMap<(String, String, String, String), Vec<(String, String)>>;

fn seen_key(e: &Entry) -> (String, String, String, String) {
    (
        e.date.clone(),
        round2(e.amount.0).to_string(),
        e.currency.clone(),
        fold(&e.name).chars().take(20).collect(),
    )
}

impl Store {
    /// Bring in one file. Movements that another file already brought are left out, so
    /// overlapping downloads do no harm.
    pub fn add_statements(&self, name: &str, bytes: &[u8]) -> Res<Vec<StatementFile>> {
        let read = bank::read(bytes)?;
        let mut seen: Seen = HashMap::new();
        for l in self.all::<BankLine>()? {
            seen.entry(seen_key(&l.entry))
                .or_default()
                .push((l.account, fold(&l.entry.purpose)));
        }
        let tx = self.conn.unchecked_transaction()?;
        let mime = if bytes.starts_with(b"PK") {
            "application/zip"
        } else {
            "text/plain"
        };
        let file = self.put_file(name, mime, bytes)?;
        let mut out = vec![];
        for s in read {
            let (from, to) = s
                .span()
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .unwrap_or_default();
            let mut st = StatementFile {
                id: new_id(),
                file: file.clone(),
                file_name: name.chars().take(200).collect(),
                format: s.format.into(),
                account: s.account.clone(),
                currency: s.currency.clone(),
                from,
                to,
                added_at: now(),
                opening: s.opening.map(Dec),
                closing: s.closing.map(Dec),
                adds_up: s.adds_up(),
                skipped: s.skipped.iter().take(200).cloned().collect(),
                ..StatementFile::default()
            };
            let fits = |a: &str| a.is_empty() || s.account.is_empty() || a == s.account;
            // The same words first, then the same day, amount and name in other words.
            let mut fresh: Vec<(usize, Entry)> = vec![];
            for (i, e) in s.entries.into_iter().enumerate() {
                let p = fold(&e.purpose);
                let hit = seen.get_mut(&seen_key(&e)).and_then(|v| {
                    v.iter()
                        .position(|(a, q)| fits(a) && *q == p)
                        .map(|at| v.swap_remove(at))
                });
                if hit.is_some() {
                    st.known += 1;
                } else {
                    fresh.push((i, e));
                }
            }
            for (i, e) in fresh {
                let hit = seen.get_mut(&seen_key(&e)).and_then(|v| {
                    v.iter()
                        .position(|(a, _)| fits(a))
                        .map(|at| v.swap_remove(at))
                });
                if hit.is_some() {
                    st.known += 1;
                    continue;
                }
                st.added += 1;
                self.put(BankLine {
                    id: new_id(),
                    statement_id: st.id.clone(),
                    account: s.account.clone(),
                    place: i as u32,
                    entry: e,
                    ..BankLine::default()
                })?;
            }
            // A file that brings nothing new is not listed twice.
            if st.added > 0 || !self.same_statement(&st)? {
                self.put(st.clone())?;
                self.log(
                    "bank statement",
                    &st.file_name,
                    Facts::from([
                        ("account".into(), st.account.clone()),
                        ("from".into(), st.from.clone()),
                        ("to".into(), st.to.clone()),
                        ("movements".into(), st.added.to_string()),
                        ("file".into(), sha(bytes)),
                    ]),
                )?;
            }
            out.push(st);
        }
        tx.commit()?;
        Ok(out)
    }

    fn same_statement(&self, s: &StatementFile) -> Res<bool> {
        Ok(self
            .all::<StatementFile>()?
            .iter()
            .any(|o| o.account == s.account && o.from <= s.from && o.to >= s.to))
    }

    /// Movements with their explanations checked: a payment taken back elsewhere opens
    /// its movement again.
    fn lines(&self) -> Res<Vec<BankLine>> {
        let mut pay = self.conn.prepare("SELECT id FROM payments")?;
        let mut live: HashSet<String> = pay
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        live.extend(self.all::<Expense>()?.into_iter().map(|e| e.id));
        let mut all: Vec<BankLine> = self.all()?;
        for l in &mut all {
            l.parts.retain(|p| live.contains(&p.id));
        }
        all.sort_by(|a, b| {
            b.entry
                .date
                .cmp(&a.entry.date)
                .then(a.statement_id.cmp(&b.statement_id))
                .then(a.place.cmp(&b.place))
        });
        Ok(all)
    }

    fn known(&self, lines: &[BankLine]) -> Res<Known> {
        let home = self.profile()?;
        let rows = self.rows()?;
        let mut skonto: HashMap<String, (u32, Decimal)> = HashMap::new();
        let mut q = self.conn.prepare(
            "SELECT id, json_extract(body,'$.skontoDays'), json_extract(body,'$.skontoPercent')
             FROM documents WHERE state='issued' AND json_extract(body,'$.skontoDays') > 0",
        )?;
        for r in q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (id, days, pct) = r?;
            if let Some(p) = parse(&pct).filter(|p| *p > Decimal::ZERO) {
                skonto.insert(id, (days, p));
            }
        }
        // Clients typed on the page have no record; their name stands in.
        let who = |r: &super::types::Row| {
            if r.client_id.is_empty() {
                fold(&r.client)
            } else {
                r.client_id.clone()
            }
        };
        let mut k = Known {
            own_iban: crate::core::iban::clean(&home.bank.iban),
            ..Known::default()
        };
        let mut client: HashMap<&str, String> = HashMap::new();
        for r in &rows {
            client.insert(&r.id, who(r));
            if r.kind == DocKind::Quote
                || !matches!(r.status, Status::Open | Status::Overdue)
                || r.open.0 <= Decimal::ZERO
            {
                continue;
            }
            k.owed.push(Owed {
                id: r.id.clone(),
                number: r.number.clone(),
                client_id: who(r),
                client: r.client.clone(),
                open: r.open.0,
                gross: r.gross.0,
                currency: r.currency.clone(),
                issued: r.issue_date.clone(),
                skonto: skonto.get(&r.id).copied(),
                refund: r.kind == DocKind::CreditNote,
            });
        }
        k.recorded = self.recorded(lines)?.into_iter().map(|r| r.0).collect();
        let expenses: Vec<Expense> = self.all()?;
        let by: HashMap<&str, &Expense> = expenses.iter().map(|e| (e.id.as_str(), e)).collect();
        let mut paid: HashSet<&str> = HashSet::new();
        for l in lines.iter().rev() {
            let mut keys = vec![fold(if l.entry.name.is_empty() {
                &l.entry.purpose
            } else {
                &l.entry.name
            })];
            if !l.entry.iban.is_empty() {
                keys.push(l.entry.iban.clone());
            }
            let mut habit = None;
            for p in &l.parts {
                if p.document_id.is_empty() {
                    paid.insert(&p.id);
                    habit = by.get(p.id.as_str()).map(|e| Habit {
                        category: e.category.clone(),
                        vat_rate: e.vat_rate.0,
                        purchase: e.purchase,
                        aside: String::new(),
                    });
                } else if let Some(c) = client.get(p.document_id.as_str())
                    && !l.entry.iban.is_empty()
                {
                    k.ibans.insert(l.entry.iban.clone(), c.clone());
                }
            }
            if !l.aside.is_empty() && l.parts.is_empty() {
                habit = Some(Habit {
                    aside: l.aside.clone(),
                    ..Habit::default()
                });
            }
            if let Some(h) = habit {
                for key in keys.into_iter().filter(|k| k.len() > 2) {
                    k.habits.insert(key, h.clone());
                }
            }
        }
        for e in expenses.iter().filter(|e| !paid.contains(e.id.as_str())) {
            k.costs.push(Cost {
                kind: CostKind::Expense,
                id: e.id.clone(),
                supplier: e.supplier.clone(),
                reference: e.reference.clone(),
                date: e.date.clone(),
                gross: e.net.0 + e.vat.0,
                others: vec![],
                iban: String::new(),
            });
        }
        for r in self.received()? {
            let r = r.received;
            let i = &r.invoice;
            if by.contains_key(r.expense_id.as_str())
                || i.currency.as_deref().unwrap_or("EUR") != home.currency
            {
                continue;
            }
            let t = i.totals.as_ref();
            let Some(due) = t
                .and_then(|t| t.due.as_deref().or(t.gross.as_deref()))
                .and_then(parse)
            else {
                continue;
            };
            k.costs.push(Cost {
                kind: CostKind::Received,
                id: r.id.clone(),
                supplier: i
                    .seller
                    .as_ref()
                    .and_then(|s| s.name.clone())
                    .unwrap_or_default(),
                reference: i.number.clone().unwrap_or_default(),
                date: i.issue_date.clone().unwrap_or_default(),
                gross: due,
                others: vec![],
                iban: i
                    .payments
                    .iter()
                    .find_map(|p| p.iban.as_deref())
                    .map(crate::core::iban::clean)
                    .unwrap_or_default(),
            });
        }
        for r in self.waiting()? {
            let g = r.guess;
            k.costs.push(Cost {
                kind: CostKind::Receipt,
                id: r.id,
                supplier: g.supplier,
                reference: g.reference,
                // Without a date the day it was added stands in.
                date: if g.date.is_empty() {
                    r.added_at.chars().take(10).collect()
                } else {
                    g.date
                },
                gross: g.gross.0,
                others: g.amounts.iter().map(|a| a.0).collect(),
                iban: g.iban,
            });
        }
        Ok(k)
    }

    /// Transfers in the books that no movement has been linked to, with their documents.
    fn recorded(&self, lines: &[BankLine]) -> Res<Vec<(Recorded, String)>> {
        let linked: HashSet<&str> = lines
            .iter()
            .flat_map(|l| l.parts.iter().map(|p| p.id.as_str()))
            .collect();
        let rows = self.rows()?;
        let by: HashMap<&str, &super::types::Row> =
            rows.iter().map(|r| (r.id.as_str(), r)).collect();
        let mut q = self
            .conn
            .prepare("SELECT id,document_id,date,amount FROM payments WHERE method='transfer'")?;
        let mut out = vec![];
        for p in q.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })? {
            let (id, doc, date, amount) = p?;
            let (Some(r), Some(amount)) = (by.get(doc.as_str()), parse(&amount)) else {
                continue;
            };
            if linked.contains(id.as_str()) {
                continue;
            }
            out.push((
                Recorded {
                    id,
                    number: r.number.clone(),
                    client_id: if r.client_id.is_empty() {
                        fold(&r.client)
                    } else {
                        r.client_id.clone()
                    },
                    client: r.client.clone(),
                    amount,
                    currency: r.currency.clone(),
                    date,
                    refund: r.kind == DocKind::CreditNote,
                },
                doc,
            ));
        }
        Ok(out)
    }

    pub fn bank(&self) -> Res<BankView> {
        let lines = self.lines()?;
        let known = self.known(&lines)?;
        let open: Vec<Movement> = lines
            .iter()
            .filter(|l| l.aside.is_empty())
            .map(|l| Movement {
                id: l.id.clone(),
                date: l.entry.date.clone(),
                rest: l.rest(),
                currency: l.entry.currency.clone(),
                name: l.entry.name.clone(),
                iban: l.entry.iban.clone(),
                purpose: l.entry.purpose.clone(),
                reference: l.entry.reference.clone(),
            })
            .collect();
        let mut found = suggest(&open, &known);
        let mut statements: Vec<StatementFile> = self.all()?;
        statements.sort_by(|a, b| b.to.cmp(&a.to).then(b.added_at.cmp(&a.added_at)));
        Ok(BankView {
            gaps: gaps(&statements),
            statements,
            rows: lines
                .into_iter()
                .map(|l| {
                    let rest = l.rest();
                    BankRow {
                        state: if !l.aside.is_empty() {
                            LineState::Aside
                        } else if rest.is_zero() {
                            LineState::Booked
                        } else {
                            LineState::Open
                        },
                        rest: Dec(rest),
                        suggestion: found.remove(&l.id),
                        line: l,
                    }
                })
                .collect(),
        })
    }

    fn line(&self, id: &str) -> Res<BankLine> {
        match self.lines()?.into_iter().find(|l| l.id == id) {
            Some(l) => Ok(l),
            None => fail("That movement is no longer here."),
        }
    }

    /// Explain one movement.
    pub fn book(&self, id: &str, what: Booking) -> Res<()> {
        let tx = self.conn.unchecked_transaction()?;
        let l = self.line(id)?;
        let what = match what {
            Booking::Suggested => {
                let v = self.bank()?;
                let s = v
                    .rows
                    .into_iter()
                    .find(|r| r.line.id == id)
                    .and_then(|r| r.suggestion);
                match s {
                    Some(s) => accept(&l, s.action),
                    None => {
                        return fail(
                            "There is no suggestion for this movement any more. Choose what it was.",
                        );
                    }
                }
            }
            w => w,
        };
        let mut desk = self.desk()?;
        self.explain_line(l, what, &mut desk)?;
        tx.commit()?;
        Ok(())
    }

    /// Book every suggestion that two facts agree on. Returns the movements, for undo.
    pub fn book_sure(&self) -> Res<Vec<String>> {
        let tx = self.conn.unchecked_transaction()?;
        let mut done = vec![];
        let mut desk = self.desk()?;
        for r in self.bank()?.rows {
            let Some(s) = r.suggestion.filter(|s| s.sure) else {
                continue;
            };
            let w = accept(&r.line, s.action);
            self.explain_line(r.line, w, &mut desk)
                .inspect(|id| done.push(id.clone()))?;
        }
        tx.commit()?;
        Ok(done)
    }

    /// What booking needs to know, read once however many movements follow.
    fn desk(&self) -> Res<Desk> {
        let lines = self.lines()?;
        Ok(Desk {
            rows: self
                .rows()?
                .into_iter()
                .map(|r| (r.id.clone(), r))
                .collect(),
            recorded: self
                .recorded(&lines)?
                .into_iter()
                .map(|r| (r.0.id.clone(), r))
                .collect(),
            taken: lines
                .into_iter()
                .flat_map(|l| l.parts.into_iter().map(|p| p.id))
                .collect(),
        })
    }

    fn explain_line(&self, mut l: BankLine, what: Booking, desk: &mut Desk) -> Res<String> {
        let rest = l.rest();
        if rest.is_zero() || !l.aside.is_empty() {
            return fail("This movement is explained already. Undo that first.");
        }
        match what {
            Booking::Suggested => return fail("There is nothing suggested here."),
            Booking::Aside { reason } => {
                let reason: String = reason.trim().chars().take(80).collect();
                l.aside = if reason.is_empty() {
                    "Not for the books".into()
                } else {
                    reason
                };
            }
            Booking::Payments { shares } => self.pay_shares(&mut l, rest, shares, desk)?,
            Booking::Recorded { id } => {
                let Some(r) = desk.recorded.remove(&id) else {
                    return fail(
                        "That payment is no longer there, or belongs to another movement.",
                    );
                };
                let (r, document_id) = r;
                let same = r.currency == l.entry.currency;
                if r.refund != rest.is_sign_negative() || (same && r.amount > rest.abs()) {
                    return fail("That payment does not fit this movement.");
                }
                l.parts.push(Part {
                    document_id,
                    id: r.id,
                    label: r.number,
                    amount: Dec(if same { r.amount } else { rest.abs() }),
                    ..Part::default()
                });
            }
            other => {
                if rest.is_sign_positive() {
                    return fail("Money that came in cannot be an expense.");
                }
                let (e, made) = match other {
                    Booking::Expense { id } => match self.one::<Expense>(&id)? {
                        Some(e) => (e, false),
                        None => return fail("That expense no longer exists."),
                    },
                    Booking::Received { id } => (self.expense_from_received(&id)?, true),
                    Booking::Receipt { id } => {
                        (self.expense_from_receipt(&id, &l, rest.abs())?, true)
                    }
                    Booking::New { expense } => (self.put(*expense)?, true),
                    _ => return fail("There is nothing to book here."),
                };
                let gross = e.net.0 + e.vat.0;
                if gross <= Decimal::ZERO {
                    return fail("The expense needs an amount above zero.");
                }
                if !desk.taken.insert(e.id.clone()) {
                    return fail("That expense already belongs to another movement.");
                }
                l.parts.push(Part {
                    id: e.id,
                    label: e.supplier,
                    amount: Dec(gross.min(rest.abs())),
                    made,
                    ..Part::default()
                });
            }
        }
        Ok(self.put(l)?.id)
    }

    fn pay_shares(
        &self,
        l: &mut BankLine,
        rest: Decimal,
        shares: Vec<ShareIn>,
        desk: &Desk,
    ) -> Res<()> {
        if shares.is_empty() {
            return fail("Choose at least one invoice.");
        }
        let mut left = rest.abs();
        let many = shares.len() > 1;
        for s in shares {
            let Some(r) = desk.rows.get(&s.document_id) else {
                return fail("That invoice no longer exists.");
            };
            if (r.kind == DocKind::CreditNote) != rest.is_sign_negative() {
                return fail(if rest.is_sign_negative() {
                    "Money that went out can only settle a credit note."
                } else {
                    "Money that came in cannot settle a credit note."
                });
            }
            let same = r.currency == l.entry.currency;
            if !same && many {
                return fail("Book an invoice in another currency on its own.");
            }
            // Another currency: the invoice gets its amount, the movement is used up.
            let used = if same { s.amount.0 } else { left };
            if used > left {
                return fail("These invoices need more than the movement brought.");
            }
            let base = Payment {
                document_id: r.id.clone(),
                date: l.entry.date.clone(),
                note: format!("Bank: {}", l.entry.name)
                    .chars()
                    .take(120)
                    .collect(),
                ..Payment::default()
            };
            let p = self.pay(Payment {
                amount: s.amount,
                method: Method::Transfer,
                ..base.clone()
            })?;
            let discount_id = if s.discount.0 > Decimal::ZERO {
                self.pay(Payment {
                    amount: s.discount,
                    method: Method::Discount,
                    ..base
                })?
                .id
            } else {
                String::new()
            };
            left -= used;
            l.parts.push(Part {
                document_id: r.id.clone(),
                id: p.id,
                discount_id,
                label: r.number.clone(),
                amount: Dec(used),
                made: true,
            });
        }
        Ok(())
    }

    /// Put movements back as they came from the bank.
    pub fn unbook(&self, ids: &[String]) -> Res<()> {
        let tx = self.conn.unchecked_transaction()?;
        for id in ids {
            let mut l = self.line(id)?;
            for p in std::mem::take(&mut l.parts) {
                if p.document_id.is_empty() {
                    if p.made {
                        self.delete_record(&p.id)?;
                    }
                } else if p.made {
                    self.unpay(&p.id)?;
                    if !p.discount_id.is_empty() {
                        self.unpay(&p.discount_id)?;
                    }
                }
            }
            l.aside.clear();
            self.put(l)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Take a statement out again. Refused while something is booked from it.
    pub fn remove_statement(&self, id: &str) -> Res<Vec<String>> {
        let mine: Vec<BankLine> = self
            .lines()?
            .into_iter()
            .filter(|l| l.statement_id == id)
            .collect();
        let booked = mine.iter().filter(|l| !l.parts.is_empty()).count();
        if booked > 0 {
            return fail(format!(
                "{booked} movement{} from this statement {} booked. Undo {} first.",
                if booked == 1 { "" } else { "s" },
                if booked == 1 { "is" } else { "are" },
                if booked == 1 { "it" } else { "them" },
            ));
        }
        let tx = self.conn.unchecked_transaction()?;
        let mut gone = vec![id.to_owned()];
        gone.extend(mine.into_iter().map(|l| l.id));
        for g in &gone {
            self.delete_record(g)?;
        }
        tx.commit()?;
        Ok(gone)
    }

    pub fn restore_records(&self, ids: &[String]) -> Res<()> {
        let tx = self.conn.unchecked_transaction()?;
        for id in ids {
            self.restore_record(id)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn category_of(&self, supplier: &str) -> Res<String> {
        let key = fold(supplier);
        let mut all: Vec<Expense> = self.all()?;
        all.retain(|e| fold(&e.supplier) == key && !e.category.is_empty());
        all.sort_by(|a, b| b.date.cmp(&a.date));
        Ok(all
            .into_iter()
            .next()
            .map(|e| e.category)
            .unwrap_or_default())
    }

    pub fn expense_from_received(&self, id: &str) -> Res<Expense> {
        let Some(mut r) = self.one::<Received>(id)? else {
            return fail("That e-invoice is no longer here.");
        };
        let home = self.profile()?;
        if r.invoice.currency.as_deref().unwrap_or("EUR") != home.currency {
            return fail("This e-invoice is in another currency. Book it by hand.");
        }
        let i = &r.invoice;
        let num = |t: Option<&String>| t.and_then(|t| parse(t)).unwrap_or_default();
        let t = i.totals.clone().unwrap_or_default();
        let mut rate = if i.breakdown.len() == 1 {
            num(i.breakdown[0].rate.as_ref())
        } else {
            Decimal::from(19)
        };
        let country = i
            .seller
            .as_ref()
            .and_then(|s| s.address.as_ref())
            .and_then(|a| a.country.clone())
            .unwrap_or_default();
        let purchase = match i.breakdown.first().and_then(|b| b.category.as_deref()) {
            Some("K") => Purchase::EuGoods,
            Some("AE")
                if country != home.seller.address.country && EU.contains(&country.as_str()) =>
            {
                Purchase::EuService
            }
            Some("AE") => Purchase::ForeignService,
            _ => Purchase::Normal,
        };
        if purchase.self_assessed() {
            rate = home.vat_rates.first().map_or(Decimal::from(19), |r| r.0);
        }
        let supplier = i
            .seller
            .as_ref()
            .and_then(|s| s.name.clone())
            .unwrap_or_else(|| r.file_name.clone());
        let e = self.put(Expense {
            date: i
                .issue_date
                .clone()
                .filter(|d| d.parse::<Date>().is_ok())
                .unwrap_or_else(|| super::today().to_string()),
            category: self.category_of(&supplier)?,
            supplier,
            reference: i.number.clone().unwrap_or_default(),
            description: i
                .lines
                .first()
                .and_then(|l| l.name.clone())
                .unwrap_or_default(),
            net: Dec(num(t.net.as_ref())),
            vat: Dec(num(t.tax.as_ref())),
            vat_rate: Dec(rate),
            receipt: r.file.clone(),
            receipt_name: r.file_name.clone(),
            received_id: r.id.clone(),
            purchase,
            ..Expense::default()
        })?;
        r.expense_id.clone_from(&e.id);
        self.put_received(&r)?;
        Ok(e)
    }

    fn expense_from_receipt(&self, id: &str, l: &BankLine, paid: Decimal) -> Res<Expense> {
        let Some(mut r) = self.one::<Receipt>(id)? else {
            return fail("That receipt is no longer here.");
        };
        let g = &r.guess;
        let supplier = if g.supplier.is_empty() {
            l.entry.name.clone()
        } else {
            g.supplier.clone()
        };
        let base = Expense {
            date: if g.date.is_empty() {
                l.entry.date.clone()
            } else {
                g.date.clone()
            },
            category: self.category_of(&supplier)?,
            supplier,
            reference: g.reference.clone(),
            description: String::new(),
            receipt: r.file.clone(),
            receipt_name: r.file_name.clone(),
            ..Expense::default()
        };
        // What the bank paid is certain; what the reader saw is not.
        let e = if g.gross.0 == paid {
            Expense {
                net: g.net,
                vat: g.vat,
                vat_rate: g.vat_rate,
                ..base
            }
        } else {
            from_gross(paid, g.vat_rate.0, Purchase::Normal, base)
        };
        let e = self.put(e)?;
        r.expense_id.clone_from(&e.id);
        self.put(r)?;
        Ok(e)
    }
}

/// Split a paid amount at a rate. Without VAT on the invoice all of it is net.
fn accept(l: &BankLine, a: Action) -> Booking {
    match a {
        Action::Payments { shares } => Booking::Payments {
            shares: shares
                .into_iter()
                .map(|s| ShareIn {
                    document_id: s.document_id,
                    amount: s.amount,
                    discount: s.discount,
                })
                .collect(),
        },
        Action::Recorded { id, .. } => Booking::Recorded { id },
        Action::Expense { id, .. } => Booking::Expense { id },
        Action::Received { id, .. } => Booking::Received { id },
        Action::Receipt { id, .. } => Booking::Receipt { id },
        Action::Aside { reason } => Booking::Aside { reason },
        Action::Again {
            supplier,
            category,
            vat_rate,
            purchase,
        } => Booking::New {
            expense: Box::new(from_gross(
                l.rest().abs(),
                vat_rate.0,
                purchase,
                Expense {
                    date: l.entry.date.clone(),
                    supplier,
                    category,
                    description: l.entry.purpose.clone(),
                    ..Expense::default()
                },
            )),
        },
    }
}

fn from_gross(gross: Decimal, rate: Decimal, purchase: Purchase, base: Expense) -> Expense {
    let vat = if purchase == Purchase::Normal {
        gross - round2(gross * Decimal::ONE_HUNDRED / (Decimal::ONE_HUNDRED + rate))
    } else {
        Decimal::ZERO
    };
    debug_assert!(
        purchase != Purchase::Normal || (percent_of(gross - vat, rate) - vat).abs() < Decimal::ONE
    );
    Expense {
        net: Dec(round2(gross - vat)),
        vat: Dec(round2(vat)),
        vat_rate: Dec(rate),
        purchase,
        ..base
    }
}

/// A closing balance that is not the next opening balance means a statement is missing.
fn gaps(all: &[StatementFile]) -> Vec<Gap> {
    let mut by: HashMap<&str, Vec<&StatementFile>> = HashMap::new();
    for s in all.iter().filter(|s| !s.from.is_empty()) {
        by.entry(&s.account).or_default().push(s);
    }
    let mut out = vec![];
    for list in by.values_mut() {
        list.sort_by(|a, b| a.from.cmp(&b.from).then(a.to.cmp(&b.to)));
        for w in list.windows(2) {
            if let (Some(a), Some(b)) = (w[0].closing, w[1].opening)
                && a.0 != b.0
                && w[1].from > w[0].to
            {
                out.push(Gap {
                    after: w[0].to.clone(),
                    before: w[1].from.clone(),
                    account: w[0].account.clone(),
                });
            }
        }
    }
    out.sort();
    out
}
