// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! ISO 20022 camt.052, .053 and .054 in any version. Names are read without their
//! namespace, because the parts used here have kept theirs from version 1 to 13.

use super::{Entry, Skipped, Statement, real_reference};
use crate::core::money::{Dec, parse};
use jiff::civil::Date;
use roxmltree::{Document, Node, ParsingOptions};
use rust_decimal::Decimal;

trait Find<'a> {
    fn all(self, name: &'static str) -> Box<dyn Iterator<Item = Node<'a, 'a>> + 'a>;
    fn at(self, path: &[&'static str]) -> Option<Node<'a, 'a>>;
    fn say(self, path: &[&'static str]) -> String;
}
impl<'a> Find<'a> for Node<'a, 'a> {
    fn all(self, name: &'static str) -> Box<dyn Iterator<Item = Node<'a, 'a>> + 'a> {
        Box::new(
            self.children()
                .filter(move |n| n.is_element() && n.tag_name().name() == name),
        )
    }
    fn at(self, path: &[&'static str]) -> Option<Node<'a, 'a>> {
        path.iter().try_fold(self, |n, p| n.all(p).next())
    }
    fn say(self, path: &[&'static str]) -> String {
        self.at(path)
            .and_then(|n| n.text())
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
}

fn day(n: Node, name: &'static str) -> Option<Date> {
    let mut s = n.say(&[name, "Dt"]);
    if s.is_empty() {
        s = n.say(&[name, "DtTm"]);
    }
    s.get(..10)?.parse().ok()
}

/// Amounts carry no sign; the indicator beside them does.
fn signed(n: Node) -> Option<Decimal> {
    let a = parse(&n.say(&["Amt"])).filter(|_| n.at(&["Amt"]).is_some())?;
    match n.say(&["CdtDbtInd"]).as_str() {
        "CRDT" => Some(a),
        "DBIT" => Some(-a),
        _ => None,
    }
}

pub fn read(xml: &str) -> Result<Vec<Statement>, String> {
    let bad = "This XML file is damaged. Download the statement from your bank again.";
    let doc = Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 6_000_000,
            ..ParsingOptions::default()
        },
    )
    .map_err(|_| bad.to_string())?;
    let mut out = vec![];
    let Some(root) = doc
        .root_element()
        .children()
        .find(|n| n.tag_name().name().starts_with("BkToCstmr"))
    else {
        return Err(super::NOT_A_STATEMENT.into());
    };
    for s in root
        .children()
        .filter(|n| ["Stmt", "Rpt", "Ntfctn"].contains(&n.tag_name().name()))
    {
        out.push(statement(s));
    }
    Ok(out)
}

fn statement(s: Node) -> Statement {
    let mut account = s.say(&["Acct", "Id", "IBAN"]);
    if account.is_empty() {
        account = s.say(&["Acct", "Id", "Othr", "Id"]);
    }
    let mut out = Statement {
        format: "CAMT",
        account: crate::core::iban::clean(&account),
        currency: s.say(&["Acct", "Ccy"]),
        ..Statement::default()
    };
    for b in s.all("Bal") {
        match b.say(&["Tp", "CdOrPrtry", "Cd"]).as_str() {
            "OPBD" | "PRCD" => out.opening = out.opening.or(signed(b)),
            // Pages carry one each; the last counts.
            "CLBD" => out.closing = signed(b).or(out.closing),
            _ => {}
        }
    }
    for (i, n) in s.all("Ntry").enumerate() {
        let place = format!("Entry {}", i + 1);
        let status = match n.at(&["Sts", "Cd"]) {
            Some(c) => c.text().unwrap_or_default().trim().to_owned(),
            None => n.say(&["Sts"]),
        };
        if status == "PDNG" || status == "INFO" {
            out.skipped.push(Skipped {
                place,
                why: "Not booked by the bank yet".into(),
            });
            continue;
        }
        let (Some(amount), Some(date)) = (signed(n), day(n, "BookgDt").or_else(|| day(n, "ValDt")))
        else {
            out.skipped.push(Skipped {
                place,
                why: "No amount or no date".into(),
            });
            continue;
        };
        let currency = n
            .at(&["Amt"])
            .and_then(|a| a.attribute("Ccy"))
            .unwrap_or(&out.currency)
            .to_owned();
        let base = Entry {
            date: date.to_string(),
            value_date: day(n, "ValDt").map(|d| d.to_string()).unwrap_or_default(),
            amount: Dec(amount),
            currency: currency.clone(),
            ..Entry::default()
        };
        let info = n.say(&["AddtlNtryInf"]);
        let txs: Vec<Node> = n
            .all("NtryDtls")
            .flat_map(|d| d.all("TxDtls").collect::<Vec<_>>())
            .collect();
        // A collected entry is taken apart only if its parts are the whole of it.
        let parts: Vec<Option<Decimal>> = txs
            .iter()
            .map(|t| {
                let a = t
                    .at(&["Amt"])
                    .or_else(|| t.at(&["AmtDtls", "TxAmt", "Amt"]))?;
                if a.attribute("Ccy").is_some_and(|c| c != currency) {
                    return None;
                }
                let v = parse(a.text()?)?;
                let sign = match t.say(&["CdtDbtInd"]).as_str() {
                    "CRDT" => Decimal::ONE,
                    "DBIT" => -Decimal::ONE,
                    _ => {
                        if amount.is_sign_negative() {
                            -Decimal::ONE
                        } else {
                            Decimal::ONE
                        }
                    }
                };
                Some(v * sign)
            })
            .collect();
        let whole =
            parts.iter().flatten().sum::<Decimal>() == amount && parts.iter().all(Option::is_some);
        if txs.len() > 1 && whole {
            for (t, a) in txs.iter().zip(parts) {
                let e = detail(*t, a.unwrap_or_default(), &info, base.clone());
                out.entries.push(e.tidy());
            }
        } else {
            let mut e = base;
            if let Some(t) = txs.first() {
                e = detail(*t, amount, &info, e);
            }
            if txs.len() > 1 {
                e.purpose = format!("{} movements in one: {info}", txs.len());
                e.name.clear();
                e.iban.clear();
            } else if e.purpose.is_empty() {
                e.purpose = info;
            }
            out.entries.push(e.tidy());
        }
    }
    if out.currency.is_empty() {
        out.currency = out
            .entries
            .first()
            .map_or("EUR".into(), |e| e.currency.clone());
    }
    out
}

fn detail(t: Node, amount: Decimal, info: &str, mut e: Entry) -> Entry {
    e.amount = Dec(amount);
    let (who, account) = if amount.is_sign_negative() {
        ("Cdtr", "CdtrAcct")
    } else {
        ("Dbtr", "DbtrAcct")
    };
    e.name = t.say(&["RltdPties", who, "Nm"]);
    if e.name.is_empty() {
        e.name = t.say(&["RltdPties", who, "Pty", "Nm"]);
    }
    e.iban = t.say(&["RltdPties", account, "Id", "IBAN"]);
    e.reference = real_reference(&t.say(&["Refs", "EndToEndId"]));
    let mut words: Vec<String> = vec![];
    for r in t.all("RmtInf") {
        words.extend(r.all("Ustrd").filter_map(|u| u.text()).map(String::from));
        for s in r.all("Strd") {
            let v = s.say(&["CdtrRefInf", "Ref"]);
            if !v.is_empty() {
                words.push(v);
            }
            words.extend(
                s.all("AddtlRmtInf")
                    .filter_map(|u| u.text())
                    .map(String::from),
            );
        }
    }
    let joined = words.join(" ");
    let (purpose, reference) = super::sepa_fields(&joined);
    e.purpose = purpose;
    if e.reference.is_empty() {
        e.reference = reference;
    }
    if e.purpose.is_empty() {
        e.purpose = t.say(&["AddtlTxInf"]);
    }
    if e.purpose.is_empty() {
        e.purpose = info.to_owned();
    }
    e
}
