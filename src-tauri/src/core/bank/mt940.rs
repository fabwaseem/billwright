// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! SWIFT MT940 as German banks write it. Banks are replacing it with CAMT, but years of
//! statements exist in it.

use super::{Entry, Skipped, Statement, sepa_fields, ymd};
use crate::core::money::{Dec, parse};
use jiff::civil::Date;
use rust_decimal::Decimal;

pub fn looks_like(s: &str) -> bool {
    let start = |t: &str| s.starts_with(t) || s.contains(&format!("\n{t}"));
    start(":20:") && start(":25:") && s.contains(":60")
}

fn amount(s: &str) -> Option<Decimal> {
    // "1234," is a whole amount.
    parse(&s.trim().replace(',', ".")).filter(|_| s.contains(|c: char| c.is_ascii_digit()))
}

fn yymmdd(s: &str) -> Option<Date> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i8>().ok();
    ymd(2000 + i16::from(n(0..2)?), n(2..4)?, n(4..6)?)
}

/// `C231101EUR1234,56`
fn balance(s: &str) -> Option<(Decimal, String)> {
    let sign = match s.get(..1)? {
        "C" => Decimal::ONE,
        "D" => -Decimal::ONE,
        _ => return None,
    };
    Some((sign * amount(s.get(10..)?)?, s.get(7..10)?.to_owned()))
}

pub fn read(s: &str) -> Result<Vec<Statement>, String> {
    // Fields start with `:NN:` at the beginning of a line; other lines carry on.
    let mut fields: Vec<(String, String)> = vec![];
    for l in s.lines() {
        let l = l.trim_end_matches('\r');
        let tag = l
            .strip_prefix(':')
            .and_then(|r| r.split_once(':'))
            .filter(|(t, _)| {
                (2..=3).contains(&t.len()) && t.as_bytes()[..2].iter().all(u8::is_ascii_digit)
            });
        match tag {
            Some((t, v)) => fields.push((t.into(), v.into())),
            None if l == "-" || l.starts_with("-}") || l.starts_with('{') => {}
            None => {
                if let Some(f) = fields.last_mut() {
                    // Purpose lines are cut at a fixed width, in the middle of words.
                    if f.0 != "86" {
                        f.1.push('\n');
                    }
                    f.1.push_str(l);
                }
            }
        }
    }
    let mut out: Vec<Statement> = vec![];
    for (tag, v) in fields {
        if tag == "20" {
            out.push(Statement {
                format: "MT940",
                ..Statement::default()
            });
            continue;
        }
        let Some(st) = out.last_mut() else { continue };
        match tag.as_str() {
            "25" => st.account = account(&v),
            "60F" | "60M" => {
                if let Some((b, c)) = balance(&v) {
                    st.opening = st.opening.or(Some(b));
                    st.currency = c;
                }
            }
            "62F" | "62M" => st.closing = balance(&v).map(|b| b.0).or(st.closing),
            "61" => match movement(&v) {
                Some(mut e) => {
                    e.currency.clone_from(&st.currency);
                    st.entries.push(e.tidy());
                }
                None => st.skipped.push(Skipped {
                    place: format!("Movement {}", st.entries.len() + st.skipped.len() + 1),
                    why: "The line is damaged".into(),
                }),
            },
            "86" => {
                if let Some(e) = st.entries.last_mut() {
                    describe(e, &v);
                }
            }
            _ => {}
        }
    }
    if out.iter().all(|s| s.account.is_empty()) {
        return Err("This MT940 file is damaged. Download the statement again.".into());
    }
    // One statement may be spread over several messages of one account.
    let mut joined: Vec<Statement> = vec![];
    for s in out {
        match joined.last_mut() {
            Some(l) if l.account == s.account && l.closing.is_some() && l.closing == s.opening => {
                l.closing = s.closing;
                l.entries.extend(s.entries);
                l.skipped.extend(s.skipped);
            }
            _ => joined.push(s),
        }
    }
    Ok(joined)
}

/// `BLZ/Konto` or an IBAN. A German bank code and account number give the IBAN.
fn account(v: &str) -> String {
    let v = v.trim();
    if let Some((blz, k)) = v.split_once('/') {
        let k: String = k.chars().take_while(char::is_ascii_digit).collect();
        if blz.len() == 8 && blz.bytes().all(|b| b.is_ascii_digit()) && (1..=10).contains(&k.len())
        {
            let body = format!("{blz}{k:0>10}");
            let rem = format!("{body}131400")
                .bytes()
                .fold(0u32, |r, b| (r * 10 + u32::from(b - b'0')) % 97);
            return format!("DE{:02}{body}", 98 - rem);
        }
    }
    crate::core::iban::clean(v)
}

/// `2311021102CR1234,56NTRFNONREF//…`
fn movement(v: &str) -> Option<Entry> {
    if !v.is_ascii() {
        return movement(&v.chars().filter(char::is_ascii).collect::<String>());
    }
    let value = yymmdd(v)?;
    let mut r = &v[6..];
    let mut date = value;
    if r.len() >= 4 && r.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
        let (m, d) = (r[..2].parse::<i8>().ok()?, r[2..4].parse::<i8>().ok()?);
        // Booked in January for a value date in December, and the other way round.
        let year = value.year()
            + match i16::from(m) - i16::from(value.month()) {
                x if x < -6 => 1,
                x if x > 6 => -1,
                _ => 0,
            };
        date = ymd(year, m, d)?;
        r = &r[4..];
    }
    let (sign, rest) = if let Some(x) = r.strip_prefix("RC") {
        (-Decimal::ONE, x)
    } else if let Some(x) = r.strip_prefix("RD") {
        (Decimal::ONE, x)
    } else if let Some(x) = r.strip_prefix('C') {
        (Decimal::ONE, x)
    } else {
        (-Decimal::ONE, r.strip_prefix('D')?)
    };
    // Third letter of the currency, optional.
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != ',')?;
    Some(Entry {
        date: date.to_string(),
        value_date: value.to_string(),
        amount: Dec(sign * amount(&rest[..end])?),
        ..Entry::default()
    })
}

/// `166?00GUTSCHRIFT?20EREF+…?21SVWZ+…?30BIC?31IBAN?32Name?33Name`
fn describe(e: &mut Entry, v: &str) {
    if !v.contains("?20") && !v.contains("?00") && !v.contains("?32") {
        let (p, r) = sepa_fields(v);
        e.purpose = p;
        e.reference = r;
        *e = std::mem::take(e).tidy();
        return;
    }
    let (mut purpose, mut name, mut kind) = (String::new(), String::new(), String::new());
    for part in v.split('?').skip(1) {
        let Some((n, t)) = part.split_at_checked(2) else {
            continue;
        };
        match n.parse::<u8>() {
            Ok(0) => kind = t.into(),
            Ok(20..=29 | 60..=63) => {
                // A key always starts a new piece; other pieces run on.
                if t.len() > 5 && t.as_bytes()[4] == b'+' {
                    purpose.push(' ');
                }
                purpose.push_str(t);
            }
            Ok(31) => e.iban = t.trim().into(),
            Ok(32 | 33) => name.push_str(t),
            _ => {}
        }
    }
    let (p, r) = sepa_fields(&purpose);
    e.purpose = if p.is_empty() { kind } else { p };
    e.reference = r;
    e.name = name;
    if !crate::core::iban::is_valid(&e.iban) {
        e.iban.clear();
    }
    *e = std::mem::take(e).tidy();
}
