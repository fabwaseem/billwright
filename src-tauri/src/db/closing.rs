// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Closing a month or a quarter: the numbers for the VAT return, and what is still
//! missing before they can be trusted.

use super::bank::{BankView, LineState};
use super::records::Record;
use super::types::Status;
use super::{Store, now, today};
use crate::core::books::{Basis, Expense};
use crate::core::chain::Facts;
use crate::core::doc::DocKind;
use crate::core::money::Dec;
use crate::core::vat::{self, Change, Filed, Filing, VatSheet};
use crate::error::{Res, fail};
use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PointKind {
    /// No bank statement reaches the end of the period.
    Statements,
    Movements,
    /// Receipts in the tray.
    Waiting,
    Received,
    /// Expenses nobody could prove.
    NoReceipt,
    Drafts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PointItem {
    pub id: String,
    pub label: String,
    pub date: String,
    pub amount: Dec,
}

/// One thing to look at. An empty list means it is in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub kind: PointKind,
    pub items: Vec<PointItem>,
    /// Remark, such as how far the statements reach.
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Closing {
    /// `2026-11` or `2026-Q4`.
    pub id: String,
    pub sheet: VatSheet,
    pub points: Vec<Point>,
    pub movements: u32,
    pub explained: u32,
    pub filed: Option<Filed>,
    /// Boxes that changed since filing.
    pub changes: Vec<Change>,
    /// The German boxes only mean something in Germany.
    pub german: bool,
    pub over: bool,
}

impl Record for Filed {
    const KIND: &'static str = "filed";
    fn id(&mut self) -> &mut String {
        &mut self.id
    }
    fn check(&self) -> Res<()> {
        Ok(())
    }
}

/// `2026-11` or `2026-Q4` as its first and last day.
pub fn span(id: &str) -> Res<(Date, Date)> {
    let bad = "Choose a month or a quarter.";
    let (y, p) = id.split_once('-').ok_or(bad)?;
    let y: i16 = y.parse().map_err(|_| bad)?;
    let (m, len) = match p.strip_prefix('Q') {
        Some(q) => {
            let q: i8 = q.parse().map_err(|_| bad)?;
            if !(1..=4).contains(&q) {
                return fail(bad);
            }
            (q * 3 - 2, 2)
        }
        None => (p.parse::<i8>().map_err(|_| bad)?, 0),
    };
    let from = Date::new(y, m, 1).map_err(|_| bad)?;
    let to = from
        .checked_add(len.months())
        .map_err(|_| bad)?
        .last_of_month();
    Ok((from, to))
}

/// The newest period that has ended.
pub fn latest(filing: Filing, today: Date) -> String {
    let last = today.first_of_month().yesterday().unwrap_or(today);
    match filing {
        Filing::Month => last.strftime("%Y-%m").to_string(),
        Filing::Quarter => {
            let q = (today.month() - 1) / 3;
            if q == 0 {
                format!("{}-Q4", today.year() - 1)
            } else {
                format!("{}-Q{q}", today.year())
            }
        }
    }
}

impl Store {
    pub fn closing(&self, id: &str) -> Res<Closing> {
        self.closing_with(id, &self.bank()?)
    }

    pub fn closing_with(&self, id: &str, bank: &BankView) -> Res<Closing> {
        let (from, to) = span(id)?;
        let p = self.profile()?;
        let within = |d: &str| d.parse::<Date>().is_ok_and(|d| d >= from && d <= to);
        let upto = |d: &str| d.parse::<Date>().is_ok_and(|d| d <= to);
        let basis = if p.paid_basis {
            Basis::Paid
        } else {
            Basis::Issued
        };
        let expenses: Vec<Expense> = self.all()?;
        let sheet = vat::sheet(&self.booked()?, &expenses, from, to, basis, p.extended);

        let mine: Vec<_> = bank
            .rows
            .iter()
            .filter(|r| within(&r.line.entry.date))
            .collect();
        let open: Vec<PointItem> = mine
            .iter()
            .filter(|r| r.state == LineState::Open)
            .map(|r| PointItem {
                id: r.line.id.clone(),
                label: if r.line.entry.name.is_empty() {
                    r.line.entry.purpose.clone()
                } else {
                    r.line.entry.name.clone()
                },
                date: r.line.entry.date.clone(),
                amount: r.rest,
            })
            .collect();
        let explained = mine.len() - open.len();
        let reaches = bank
            .statements
            .iter()
            .map(|s| s.to.as_str())
            .max()
            .unwrap_or_default();
        let begins = bank
            .statements
            .iter()
            .map(|s| s.from.as_str())
            .min()
            .unwrap_or_default();
        let end = to.min(today());
        // Weekends and quiet days have no movements, so a few days are no hole.
        let covered = reaches
            .parse::<Date>()
            .is_ok_and(|r| r.saturating_add(4.days()) >= end);
        let started = begins
            .parse::<Date>()
            .is_ok_and(|b| b <= from.saturating_add(4.days()));
        let mut points = vec![Point {
            kind: PointKind::Statements,
            items: if covered && !started {
                vec![PointItem {
                    id: "start".into(),
                    label: String::new(),
                    date: begins.to_owned(),
                    amount: Dec::default(),
                }]
            } else if covered {
                bank.gaps
                    .iter()
                    .filter(|g| within(&g.after) || within(&g.before))
                    .map(|g| PointItem {
                        id: g.account.clone(),
                        label: g.after.clone(),
                        date: g.before.clone(),
                        amount: Dec::default(),
                    })
                    .collect()
            } else {
                vec![PointItem {
                    id: String::new(),
                    label: String::new(),
                    date: end.to_string(),
                    amount: Dec::default(),
                }]
            },
            note: reaches.to_owned(),
        }];
        let mut add = |kind, items| {
            points.push(Point {
                kind,
                items,
                note: String::new(),
            });
        };
        add(PointKind::Movements, open);
        add(
            PointKind::Waiting,
            self.waiting()?
                .into_iter()
                // A receipt without a date could belong to any period.
                .filter(|r| r.guess.date.is_empty() || upto(&r.guess.date))
                .map(|r| PointItem {
                    id: r.id,
                    label: if r.guess.supplier.is_empty() {
                        r.file_name
                    } else {
                        r.guess.supplier
                    },
                    date: r.guess.date,
                    amount: r.guess.gross,
                })
                .collect(),
        );
        let booked: std::collections::HashSet<&str> =
            expenses.iter().map(|e| e.id.as_str()).collect();
        add(
            PointKind::Received,
            self.received()?
                .into_iter()
                .map(|r| r.received)
                .filter(|r| {
                    !booked.contains(r.expense_id.as_str())
                        && r.invoice.issue_date.as_deref().is_some_and(upto)
                })
                .map(|r| PointItem {
                    label: r
                        .invoice
                        .seller
                        .as_ref()
                        .and_then(|s| s.name.clone())
                        .unwrap_or(r.file_name),
                    date: r.invoice.issue_date.clone().unwrap_or_default(),
                    amount: Dec(r
                        .invoice
                        .totals
                        .as_ref()
                        .and_then(|t| t.gross.as_deref())
                        .and_then(crate::core::money::parse)
                        .unwrap_or_default()),
                    id: r.id,
                })
                .collect(),
        );
        add(
            PointKind::NoReceipt,
            expenses
                .iter()
                .filter(|e| within(&e.date) && e.receipt.is_empty() && e.received_id.is_empty())
                .map(|e| PointItem {
                    id: e.id.clone(),
                    label: e.supplier.clone(),
                    date: e.date.clone(),
                    amount: Dec(e.net.0 + e.vat.0),
                })
                .collect(),
        );
        add(
            PointKind::Drafts,
            self.rows()?
                .into_iter()
                .filter(|r| {
                    r.status == Status::Draft && r.kind != DocKind::Quote && within(&r.issue_date)
                })
                .map(|r| PointItem {
                    id: r.id,
                    label: r.client,
                    date: r.issue_date,
                    amount: r.home_gross,
                })
                .collect(),
        );
        let filed = self.one::<Filed>(id)?;
        Ok(Closing {
            id: id.into(),
            changes: filed
                .as_ref()
                .map(|f| vat::changes(f, &sheet))
                .unwrap_or_default(),
            filed,
            sheet,
            points,
            movements: mine.len() as u32,
            explained: explained as u32,
            german: p.seller.address.country == "DE",
            over: to < today(),
        })
    }

    /// Remember what was filed. Later changes to the period then show.
    pub fn mark_filed(&self, id: &str, on: bool) -> Res<()> {
        let c = self.closing(id)?;
        let tx = self.conn.unchecked_transaction()?;
        if on {
            let values = vat::values(&c.sheet);
            let facts: Facts = values
                .iter()
                .map(|(k, v)| (format!("box {k}"), v.0.to_string()))
                .collect();
            self.put(Filed {
                id: id.into(),
                at: now(),
                payable: c.sheet.payable,
                values,
            })?;
            self.log("vat return filed", id, facts)?;
        } else if c.filed.is_some() {
            self.delete_record(id)?;
            self.log("vat return reopened", id, Facts::new())?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn periods() {
        assert_eq!(
            span("2026-11").unwrap(),
            (date(2026, 11, 1), date(2026, 11, 30))
        );
        assert_eq!(
            span("2026-Q4").unwrap(),
            (date(2026, 10, 1), date(2026, 12, 31))
        );
        for bad in ["", "2026", "2026-13", "2026-Q5", "x-Q1", "2026-Q0"] {
            assert!(span(bad).is_err(), "{bad}");
        }
        assert_eq!(latest(Filing::Quarter, date(2026, 12, 24)), "2026-Q3");
        assert_eq!(latest(Filing::Quarter, date(2027, 1, 2)), "2026-Q4");
        assert_eq!(latest(Filing::Month, date(2027, 1, 2)), "2026-12");
    }
}
