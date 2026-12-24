// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Finds out what a movement on the account was for. Every suggestion carries its
//! reasons in words, and only one that two independent facts agree on counts as sure.

use super::fold;
use crate::core::money::{Dec, percent_of, plain};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::Serialize;
use specta::Type;
use std::collections::{HashMap, HashSet};

/// An invoice someone still owes, or a credit note still to be paid out.
#[derive(Clone, Debug, Default)]
pub struct Owed {
    pub id: String,
    pub number: String,
    pub client_id: String,
    pub client: String,
    pub open: Decimal,
    pub gross: Decimal,
    pub currency: String,
    pub issued: String,
    /// Days and per cent of an agreed early payment discount.
    pub skonto: Option<(u32, Decimal)>,
    /// True for a credit note: the money goes out.
    pub refund: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CostKind {
    Expense,
    Received,
    Receipt,
}

/// Something that was, or will have been, paid.
#[derive(Clone, Debug)]
pub struct Cost {
    pub kind: CostKind,
    pub id: String,
    pub supplier: String,
    pub reference: String,
    pub date: String,
    pub gross: Decimal,
    /// Other amounts on the paper, when the total was a guess.
    pub others: Vec<Decimal>,
    pub iban: String,
}

/// A payment typed in by hand before the statement came.
#[derive(Clone, Debug, Default)]
pub struct Recorded {
    pub id: String,
    pub number: String,
    pub client_id: String,
    pub client: String,
    pub amount: Decimal,
    pub currency: String,
    pub date: String,
    pub refund: bool,
}

/// How the last payment to or from the same party was booked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Habit {
    pub category: String,
    pub vat_rate: Decimal,
    pub purchase: crate::core::books::Purchase,
    /// Not a business expense, and why.
    pub aside: String,
}

#[derive(Clone, Debug, Default)]
pub struct Known {
    pub owed: Vec<Owed>,
    pub costs: Vec<Cost>,
    pub recorded: Vec<Recorded>,
    /// Account numbers seen on booked payments, and whose they are.
    pub ibans: HashMap<String, String>,
    /// Habits by account number and by folded name.
    pub habits: HashMap<String, Habit>,
    pub own_iban: String,
}

#[derive(Clone, Debug, Default)]
pub struct Movement {
    pub id: String,
    pub date: String,
    /// What is still unexplained, signed.
    pub rest: Decimal,
    pub currency: String,
    pub name: String,
    pub iban: String,
    pub purpose: String,
    pub reference: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "PaidShare")]
pub struct Share {
    pub document_id: String,
    pub number: String,
    pub client: String,
    /// In the currency of the document.
    pub amount: Dec,
    /// Early payment discount taken with it.
    pub discount: Dec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Action {
    Payments {
        shares: Vec<Share>,
    },
    /// The payment is in the books already. Only the link is missing.
    #[serde(rename_all = "camelCase")]
    Recorded {
        id: String,
        number: String,
        client: String,
    },
    #[serde(rename_all = "camelCase")]
    Expense {
        id: String,
        supplier: String,
    },
    #[serde(rename_all = "camelCase")]
    Received {
        id: String,
        supplier: String,
    },
    #[serde(rename_all = "camelCase")]
    Receipt {
        id: String,
        supplier: String,
    },
    /// Book it like the last one from the same party.
    #[serde(rename_all = "camelCase")]
    Again {
        supplier: String,
        category: String,
        vat_rate: Dec,
        purchase: crate::core::books::Purchase,
    },
    #[serde(rename_all = "camelCase")]
    Aside {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub action: Action,
    /// Two independent facts agree. Only these are booked together.
    pub sure: bool,
    pub why: Vec<String>,
}

const LEGAL: &[&str] = &[
    "GMBH",
    "MBH",
    "UG",
    "AG",
    "KG",
    "CO",
    "OHG",
    "GBR",
    "EK",
    "EG",
    "EV",
    "SE",
    "SARL",
    "SAS",
    "SASU",
    "EURL",
    "SA",
    "LTD",
    "LIMITED",
    "INC",
    "LLC",
    "BV",
    "NV",
    "SRL",
    "SPA",
    "PLC",
    "HERR",
    "FRAU",
    "UND",
    "DER",
    "DIE",
    "DAS",
    "THE",
    "HAFTUNGSBESCHRAENKT",
    "FIRMA",
    "ODER",
];

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .map(fold)
        .filter(|w| w.len() >= 2 && !LEGAL.contains(&w.as_str()))
        .collect()
}

/// Whether two spellings mean the same party. Banks cut names off and leave out legal
/// forms, so most of the words of the shorter one must appear in the other.
pub fn same_party(a: &str, b: &str) -> bool {
    let (a, b) = (words(a), words(b));
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if short.is_empty() {
        return false;
    }
    let hit = |w: &String| {
        long.iter().any(|l| {
            l == w
                || (w.len() >= 4 && l.starts_with(w.as_str()))
                || (l.len() >= 4 && w.starts_with(l.as_str()))
        })
    };
    let hits: Vec<&String> = short.iter().filter(|w| hit(w)).collect();
    hits.iter().any(|w| w.len() >= 4) && hits.len() * 3 >= short.len() * 2
}

/// Whether the text names this document number. People drop dashes, banks break lines in
/// the middle of it, so anything that is not a letter or digit is passed over. A digit
/// right before or after would make it another number.
pub fn names_number(text: &str, number: &str) -> bool {
    let want: Vec<char> = fold(number).chars().collect();
    if want.len() < 3 || !want.iter().any(char::is_ascii_digit) {
        return false;
    }
    let t: Vec<char> = text.chars().flat_map(char::to_uppercase).collect();
    (0..t.len()).any(|i| {
        if t[i] != want[0]
            || (i > 0
                && t[i - 1].is_alphanumeric()
                && t[i - 1].is_ascii_digit() == t[i].is_ascii_digit())
        {
            return false;
        }
        let (mut j, mut k, mut gap) = (i, 0, 0);
        while k < want.len() {
            let Some(c) = t.get(j) else { return false };
            if *c == want[k] {
                k += 1;
                gap = 0;
            } else if c.is_alphanumeric() {
                return false;
            } else {
                gap += 1;
                if gap > 3 {
                    return false;
                }
            }
            j += 1;
        }
        t.get(j).is_none_or(|c| !c.is_ascii_digit())
    })
}

/// The digits of a number on their own: "RE-2026-0042" is often paid as "2026-0042" or
/// "Rechnung 20260042". Too short ones would fit anything.
fn names_digits(text: &str, number: &str) -> bool {
    let tail = number.trim_start_matches(|c: char| !c.is_ascii_digit());
    let digits = tail.chars().filter(char::is_ascii_digit).count();
    digits >= 5 && tail.len() < number.len() && names_number(text, tail)
}

fn day(s: &str) -> Option<Date> {
    s.parse().ok()
}
fn days_between(a: &str, b: &str) -> Option<i32> {
    day(a)?.until(day(b)?).ok().map(|s| s.get_days())
}

/// Suggestions by movement. Nothing is promised to two movements at once.
pub fn suggest(moves: &[Movement], known: &Known) -> HashMap<String, Suggestion> {
    let mut out: HashMap<String, Suggestion> = HashMap::new();
    let mut left: HashMap<&str, Decimal> =
        known.owed.iter().map(|o| (o.id.as_str(), o.open)).collect();
    let mut used: HashSet<&str> = HashSet::new();
    let mut order: Vec<&Movement> = moves.iter().filter(|m| !m.rest.is_zero()).collect();
    order.sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)));
    // Sure ones first, so that a guess never takes what a fact needs.
    for only_sure in [true, false] {
        for m in &order {
            if out.contains_key(&m.id) {
                continue;
            }
            let found = if own_transfer(m, known) {
                Some(aside(
                    "Transfer between my accounts",
                    "It names your own account number".into(),
                    true,
                ))
            } else {
                recorded(m, known, &used, true)
                    .or_else(|| owed(m, known, &left).filter(|s| s.sure))
                    .or_else(|| recorded(m, known, &used, false))
                    .or_else(|| owed(m, known, &left))
                    .or_else(|| {
                        if m.rest.is_sign_negative() {
                            cost(m, known, &used)
                        } else {
                            None
                        }
                    })
            }
            .or_else(|| habit(m, known));
            let Some(s) = found.filter(|s| s.sure || !only_sure) else {
                continue;
            };
            match &s.action {
                Action::Payments { shares } => {
                    for x in shares {
                        if let Some(l) = known
                            .owed
                            .iter()
                            .find(|o| o.id == x.document_id)
                            .and_then(|o| left.get_mut(o.id.as_str()))
                        {
                            *l -= x.amount.0 + x.discount.0;
                        }
                    }
                }
                Action::Recorded { id, .. } => {
                    if let Some(r) = known.recorded.iter().find(|r| r.id == *id) {
                        used.insert(&r.id);
                    }
                }
                Action::Expense { id, .. }
                | Action::Received { id, .. }
                | Action::Receipt { id, .. } => {
                    if let Some(c) = known.costs.iter().find(|c| c.id == *id) {
                        used.insert(&c.id);
                    }
                }
                _ => {}
            }
            out.insert(m.id.clone(), s);
        }
    }
    out
}

fn own_transfer(m: &Movement, k: &Known) -> bool {
    !k.own_iban.is_empty() && m.iban == k.own_iban
}

fn aside(reason: &str, why: String, sure: bool) -> Suggestion {
    Suggestion {
        action: Action::Aside {
            reason: reason.into(),
        },
        sure,
        why: vec![why],
    }
}

fn share(o: &Owed, amount: Decimal, discount: Decimal) -> Share {
    Share {
        document_id: o.id.clone(),
        number: o.number.clone(),
        client: o.client.clone(),
        amount: Dec(amount),
        discount: Dec(discount),
    }
}

/// The agreed early payment discount, if this amount is the invoice less that discount.
fn skonto(o: &Owed, open: Decimal, paid: Decimal) -> Option<Decimal> {
    let (_, pct) = o.skonto?;
    let off = percent_of(o.gross, pct);
    (open == o.gross && off > Decimal::ZERO && (o.gross - off - paid).abs() <= Decimal::new(2, 2))
        .then(|| open - paid)
}

/// A payment recorded by hand: the same amount within a few days, and for a sure one the
/// number, the name or the account as well.
fn recorded(m: &Movement, k: &Known, used: &HashSet<&str>, sure: bool) -> Option<Suggestion> {
    let text = format!("{} {}", m.purpose, m.reference);
    if !sure
        && let Some(r) = k.recorded.iter().find(|r| {
            r.currency != m.currency
                && r.refund == m.rest.is_sign_negative()
                && !used.contains(r.id.as_str())
                && names_number(&text, &r.number)
                && days_between(&r.date, &m.date).is_some_and(|d| d.abs() <= 10)
        })
    {
        return Some(Suggestion {
            action: Action::Recorded {
                id: r.id.clone(),
                number: r.number.clone(),
                client: r.client.clone(),
            },
            sure: false,
            why: vec![
                format!("The purpose names {}", r.number),
                format!(
                    "You recorded {} {} on {}, and the bank changed it into {}",
                    r.amount, r.currency, r.date, m.currency
                ),
            ],
        });
    }
    let near: Vec<&Recorded> = k
        .recorded
        .iter()
        .filter(|r| {
            r.refund == m.rest.is_sign_negative()
                && r.amount == m.rest.abs()
                && r.currency == m.currency
                && !used.contains(r.id.as_str())
                && days_between(&r.date, &m.date)
                    .is_some_and(|d| d.abs() <= if sure { 10 } else { 4 })
        })
        .collect();
    let proof = |r: &Recorded| {
        if names_number(&text, &r.number) {
            Some(format!("The purpose names {}", r.number))
        } else if same_party(&r.client, &m.name) {
            Some("The name is that of the client".to_owned())
        } else if !m.iban.is_empty() && k.ibans.get(&m.iban) == Some(&r.client_id) {
            Some("The client has paid from this account before".to_owned())
        } else {
            None
        }
    };
    let (r, first) = if sure {
        near.iter().find_map(|r| proof(r).map(|p| (*r, p)))?
    } else {
        let [r] = near[..] else { return None };
        (
            r,
            "No other payment has this amount in these days".to_owned(),
        )
    };
    Some(Suggestion {
        action: Action::Recorded {
            id: r.id.clone(),
            number: r.number.clone(),
            client: r.client.clone(),
        },
        sure,
        why: vec![
            first,
            format!("You recorded exactly this amount on {}", r.date),
        ],
    })
}

fn owed(m: &Movement, k: &Known, left: &HashMap<&str, Decimal>) -> Option<Suggestion> {
    let refund = m.rest.is_sign_negative();
    let paid = m.rest.abs();
    let text = format!("{} {}", m.purpose, m.reference);
    let open: Vec<(&Owed, Decimal)> = k
        .owed
        .iter()
        .filter(|o| o.refund == refund)
        .filter_map(|o| Some((o, *left.get(o.id.as_str())?)))
        .filter(|(o, l)| {
            *l > Decimal::ZERO && days_between(&o.issued, &m.date).is_none_or(|d| d >= -3)
        })
        .collect();
    let payer = k.ibans.get(&m.iban).filter(|_| !m.iban.is_empty());
    let same_iban = |o: &Owed| payer.is_some_and(|c| *c == o.client_id && !c.is_empty());
    let same_name = |o: &Owed| same_party(&o.client, &m.name);
    let mut why = vec![];

    // 1. The number is in the purpose.
    let mut named: Vec<(&Owed, Decimal)> = open
        .iter()
        .filter(|(o, _)| names_number(&text, &o.number))
        .copied()
        .collect();
    let mut exact_number = true;
    if named.is_empty() {
        named = open
            .iter()
            .filter(|(o, _)| names_digits(&text, &o.number))
            .copied()
            .collect();
        exact_number = false;
    }
    if !named.is_empty() {
        let list = named
            .iter()
            .map(|x| x.0.number.clone())
            .collect::<Vec<_>>()
            .join(", ");
        why.push(format!("The purpose names {list}"));
        // Digits alone need the name or the account to agree.
        exact_number |= named.iter().any(|(o, _)| same_iban(o) || same_name(o));
        if named.iter().any(|(o, _)| o.currency != m.currency) {
            let (o, l) = named[0];
            if named.len() > 1 {
                return None;
            }
            why.push(format!(
                "The invoice is in {}, the money came in {}",
                o.currency, m.currency
            ));
            return Some(Suggestion {
                action: Action::Payments {
                    shares: vec![share(o, l, Decimal::ZERO)],
                },
                sure: false,
                why,
            });
        }
        let total: Decimal = named.iter().map(|x| x.1).sum();
        if total == paid {
            why.push(if named.len() == 1 {
                "The amount is exactly what is open".into()
            } else {
                "Together they are exactly this amount".into()
            });
            return Some(Suggestion {
                action: Action::Payments {
                    shares: named
                        .iter()
                        .map(|(o, l)| share(o, *l, Decimal::ZERO))
                        .collect(),
                },
                sure: exact_number,
                why,
            });
        }
        if let [(o, l)] = named[..]
            && let Some(off) = skonto(o, l, paid)
        {
            let days = days_between(&o.issued, &m.date).unwrap_or(0);
            let allowed = o.skonto.map_or(0, |x| x.0 as i32);
            let pct = plain(o.skonto.map_or(Decimal::ZERO, |x| x.1));
            let in_time = days <= allowed;
            why.push(if in_time {
                format!("It is the total less the agreed {pct} % for paying within {allowed} days")
            } else {
                format!(
                    "It is the total less {pct} %, but paid after {days} days instead of {allowed}"
                )
            });
            return Some(Suggestion {
                action: Action::Payments {
                    shares: vec![share(o, paid, off)],
                },
                sure: in_time && exact_number,
                why,
            });
        }
        // Fill the named ones, oldest first, and say what does not fit.
        named.sort_by(|a, b| {
            a.0.issued
                .cmp(&b.0.issued)
                .then(a.0.number.cmp(&b.0.number))
        });
        let mut rest = paid;
        let mut shares = vec![];
        for (o, l) in named {
            let a = rest.min(l);
            if a > Decimal::ZERO {
                shares.push(share(o, a, Decimal::ZERO));
                rest -= a;
            }
        }
        why.push(if rest > Decimal::ZERO {
            format!("{} more came in than is open", amount(rest))
        } else {
            format!("{} is still missing", amount(total - paid))
        });
        return Some(Suggestion {
            action: Action::Payments { shares },
            sure: false,
            why,
        });
    }

    // 2. No number, but it is someone who owes money.
    let mine: Vec<(&Owed, Decimal)> = open
        .iter()
        .filter(|(o, _)| o.currency == m.currency && (same_iban(o) || same_name(o)))
        .copied()
        .collect();
    if let Some((o, _)) = mine.first() {
        why.push(if same_iban(o) {
            format!("{} paid from this account before", o.client)
        } else {
            format!("The name fits {}", o.client)
        });
        let hits: Vec<_> = mine.iter().filter(|(_, l)| *l == paid).collect();
        if let [(o, l)] = hits[..] {
            why.push(format!("Only {} is open with this amount", o.number));
            return Some(Suggestion {
                action: Action::Payments {
                    shares: vec![share(o, *l, Decimal::ZERO)],
                },
                sure: true,
                why,
            });
        }
        if hits.len() > 1 {
            let (o, l) = hits
                .iter()
                .min_by(|a, b| a.0.issued.cmp(&b.0.issued))
                .copied()?;
            why.push(format!(
                "{} invoices have this amount. This is the oldest",
                hits.len()
            ));
            return Some(Suggestion {
                action: Action::Payments {
                    shares: vec![share(o, *l, Decimal::ZERO)],
                },
                sure: false,
                why,
            });
        }
        if let Some((o, l, off)) = mine
            .iter()
            .find_map(|(o, l)| Some((*o, *l, skonto(o, *l, paid)?)))
        {
            why.push(format!(
                "It is the total of {} less the agreed discount",
                o.number
            ));
            debug_assert_eq!(l, paid + off);
            return Some(Suggestion {
                action: Action::Payments {
                    shares: vec![share(o, paid, off)],
                },
                sure: false,
                why,
            });
        }
        if let Some(set) = adds_to(&mine, paid) {
            why.push(format!(
                "{} together are exactly this amount",
                set.iter()
                    .map(|x| x.0.number.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            return Some(Suggestion {
                action: Action::Payments {
                    shares: set
                        .iter()
                        .map(|(o, l)| share(o, *l, Decimal::ZERO))
                        .collect(),
                },
                sure: false,
                why,
            });
        }
        // Less than the only open invoice: most likely a first instalment.
        let [(o, l)] = mine[..] else { return None };
        if paid > l {
            return None;
        }
        why.push(format!(
            "{} is the only open invoice, and {} would still be missing",
            o.number,
            amount(l - paid)
        ));
        return Some(Suggestion {
            action: Action::Payments {
                shares: vec![share(o, paid, Decimal::ZERO)],
            },
            sure: false,
            why,
        });
    }

    // 3. Only the amount fits, and only one invoice has it.
    let hits: Vec<_> = open
        .iter()
        .filter(|(o, l)| o.currency == m.currency && *l == paid)
        .collect();
    if let [(o, l)] = hits[..] {
        return Some(Suggestion {
            action: Action::Payments {
                shares: vec![share(o, *l, Decimal::ZERO)],
            },
            sure: false,
            why: vec![format!(
                "Only {} is open with this amount. The name does not fit",
                o.number
            )],
        });
    }
    None
}

fn amount(d: Decimal) -> String {
    crate::core::money::round2(d).to_string()
}

/// The one set of invoices that adds up to the amount. Two such sets prove nothing.
fn adds_to<'a>(list: &[(&'a Owed, Decimal)], want: Decimal) -> Option<Vec<(&'a Owed, Decimal)>> {
    let list = &list[..list.len().min(14)];
    let mut found: Option<u32> = None;
    for set in 1u32..1 << list.len() {
        if set.count_ones() < 2 {
            continue;
        }
        let sum: Decimal = list
            .iter()
            .enumerate()
            .filter(|(i, _)| set & (1 << i) != 0)
            .map(|(_, x)| x.1)
            .sum();
        if sum == want {
            if found.is_some() {
                return None;
            }
            found = Some(set);
        }
    }
    let set = found?;
    Some(
        list.iter()
            .enumerate()
            .filter(|(i, _)| set & (1 << i) != 0)
            .map(|(_, x)| *x)
            .collect(),
    )
}

fn cost(m: &Movement, k: &Known, used: &HashSet<&str>) -> Option<Suggestion> {
    if m.currency != "EUR" && k.costs.is_empty() {
        return None;
    }
    let paid = m.rest.abs();
    let text = format!("{} {}", m.purpose, m.reference);
    let mut best: Option<(u32, &Cost, Vec<String>)> = None;
    let mut tie = false;
    for c in k
        .costs
        .iter()
        .filter(|c| (c.gross == paid || c.others.contains(&paid)) && !used.contains(c.id.as_str()))
    {
        // Paid from a week before the invoice date to four months after it.
        let Some(d) = days_between(&c.date, &m.date) else {
            continue;
        };
        if !(-10..=125).contains(&d) {
            continue;
        }
        let total = c.gross == paid;
        let mut why = vec![
            if total {
                "The amount is the same"
            } else {
                "The amount stands on the receipt, but not as its total"
            }
            .to_string(),
        ];
        let mut score = u32::from(total);
        if names_number(&text, &c.reference) {
            why.push(format!("The purpose names {}", c.reference));
            score += 4;
        }
        if !c.iban.is_empty() && c.iban == m.iban {
            why.push("It went to the account on the invoice".into());
            score += 4;
        } else if same_party(&c.supplier, &m.name) || same_party(&c.supplier, &m.purpose) {
            why.push(format!("The name fits {}", c.supplier));
            score += 4;
        }
        if score == 0 || (score == 1 && d.abs() > 14) {
            continue;
        }
        let near = 1000 - d.unsigned_abs();
        let rank = score * 1000 + near;
        match &best {
            Some((r, ..)) if *r > rank => {}
            Some((r, ..)) if *r == rank => tie = true,
            _ => {
                tie = false;
                best = Some((rank, c, why));
            }
        }
    }
    let (rank, c, why) = best?;
    let (id, supplier) = (c.id.clone(), c.supplier.clone());
    Some(Suggestion {
        action: match c.kind {
            CostKind::Expense => Action::Expense { id, supplier },
            CostKind::Received => Action::Received { id, supplier },
            CostKind::Receipt => Action::Receipt { id, supplier },
        },
        sure: rank >= 5000 && !tie,
        why,
    })
}

/// Names that say by themselves what a payment is.
fn habit(m: &Movement, k: &Known) -> Option<Suggestion> {
    let who = if m.name.is_empty() {
        &m.purpose
    } else {
        &m.name
    };
    let h = k
        .habits
        .get(&m.iban)
        .filter(|_| !m.iban.is_empty())
        .or_else(|| k.habits.get(&fold(who)));
    if let Some(h) = h {
        if !h.aside.is_empty() {
            return Some(aside(
                &h.aside,
                format!("You set the last one from {who} aside for the same reason"),
                false,
            ));
        }
        if m.rest.is_sign_negative() {
            return Some(Suggestion {
                action: Action::Again {
                    supplier: who.clone(),
                    category: h.category.clone(),
                    vat_rate: Dec(h.vat_rate),
                    purchase: h.purchase,
                },
                sure: false,
                why: vec![format!(
                    "Booked like the last payment to {who}. There is no receipt yet"
                )],
            });
        }
    }
    let f = fold(&format!("{} {}", m.name, m.purpose));
    if f.contains("FINANZAMT") || f.contains("FINANZKASSE") || f.contains("STEUERVERWALTUNG") {
        return Some(aside(
            "Tax",
            "The tax office is on the other side".into(),
            false,
        ));
    }
    None
}
