// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! CSV exports. Every bank has its own, with lines above the header, its own names for
//! the columns, its own separators and its own encoding. The columns are found by name.

use super::{Entry, Skipped, Statement, fold, sepa_fields, ymd};
use crate::core::iban;
use crate::core::money::{Dec, parse};
use jiff::civil::Date;
use rust_decimal::Decimal;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Col {
    Date,
    Value,
    Amount,
    Out,
    In,
    Sign,
    Name,
    Payer,
    Payee,
    Iban,
    Purpose,
    Kind,
    Currency,
    Status,
    Balance,
    Reference,
    Own,
}

/// Column names, folded. The first name that fits wins, so the order within a kind matters.
const NAMES: &[(Col, &[&str])] = &[
    (
        Col::Date,
        &[
            "BUCHUNGSTAG",
            "BUCHUNGSDATUM",
            "BUCHUNG",
            "DATUM",
            "BOOKINGDATE",
            "COMPLETEDDATE",
            "DATE",
            "DATEOPERATION",
            "DATEDOPERATION",
            "DATEDECOMPTABILISATION",
            "DATECOMPTABLE",
            "FINISHEDON",
            "TRANSACTIONDATE",
            "SETTLEMENTDATEUTC",
            "OPERATIONDATELOCAL",
        ],
    ),
    (
        Col::Value,
        &[
            "VALUTA",
            "VALUTADATUM",
            "WERTSTELLUNG",
            "WERTSTELLUNGSTAG",
            "WERT",
            "VALUEDATE",
            "VALUE",
            "DATEDEVALEUR",
            "DATEVALEUR",
        ],
    ),
    (
        Col::Amount,
        &[
            "BETRAG",
            "BETRAGEUR",
            "BETRAGINEUR",
            "UMSATZINEUR",
            "UMSATZ",
            "AMOUNT",
            "AMOUNTEUR",
            "MONTANT",
            "MONTANTEUR",
            "TOTALAMOUNTINCLVAT",
        ],
    ),
    (
        Col::Out,
        &[
            "SOLL",
            "SOLLEUR",
            "BELASTUNG",
            "BELASTUNGINEUR",
            "AUSGANG",
            "DEBIT",
            "DEBITEUR",
            "DEBITEUROS",
            "PAIDOUT",
            "MONEYOUT",
        ],
    ),
    (
        Col::In,
        &[
            "HABEN",
            "HABENEUR",
            "GUTSCHRIFT",
            "GUTSCHRIFTINEUR",
            "EINGANG",
            "CREDIT",
            "CREDITEUR",
            "CREDITEUROS",
            "PAIDIN",
            "MONEYIN",
        ],
    ),
    (
        Col::Sign,
        &["SOLLHABEN", "SH", "SOLLHABENKENNZEICHEN", "SHKENNZEICHEN"],
    ),
    (
        Col::Name,
        &[
            "BEGUENSTIGTERZAHLUNGSPFLICHTIGER",
            "NAMEZAHLUNGSBETEILIGTER",
            "AUFTRAGGEBEREMPFAENGER",
            "AUFTRAGGEBERBEGUENSTIGTER",
            "AUFTRAGGEBERZAHLUNGSEMPFAENGER",
            "BEGUENSTIGTERAUFTRAGGEBER",
            "EMPFAENGERZAHLUNGSPFLICHTIGER",
            "SENDEREMPFAENGER",
            "ZAHLUNGSBETEILIGTER",
            "PARTNERNAME",
            "COUNTERPARTYNAME",
            "COUNTERPARTY",
            "BENEFICIARY",
            "PAYEE",
            "EMPFAENGER",
            "NAME",
            "TIERS",
        ],
    ),
    (
        Col::Payer,
        &[
            "ZAHLUNGSPFLICHTIGER",
            "AUFTRAGGEBER",
            "SOURCENAME",
            "PAYERNAME",
        ],
    ),
    (
        Col::Payee,
        &[
            "ZAHLUNGSEMPFAENGERIN",
            "ZAHLUNGSEMPFAENGER",
            "TARGETNAME",
            "PAYEENAME",
        ],
    ),
    (
        Col::Iban,
        &[
            "KONTONUMMERIBAN",
            "IBANZAHLUNGSBETEILIGTER",
            "PARTNERIBAN",
            "COUNTERPARTYIBAN",
            "IBANKONTONUMMER",
            "IBAN",
            "KONTONUMMER",
            "ACCOUNTNUMBER",
        ],
    ),
    (
        Col::Purpose,
        &[
            "VERWENDUNGSZWECK",
            "VORGANGVERWENDUNGSZWECK",
            "PAYMENTREFERENCE",
            "BUCHUNGSDETAILS",
            "LIBELLE",
            "LIBELLEOPERATION",
            "DESCRIPTION",
            "REFERENCE",
            "MEMO",
        ],
    ),
    (
        Col::Kind,
        &[
            "BUCHUNGSTEXT",
            "UMSATZTYP",
            "UMSATZART",
            "TRANSAKTIONSTYP",
            "TRANSACTIONTYPE",
            "TYPE",
        ],
    ),
    (
        Col::Currency,
        &["WAEHRUNG", "CURRENCY", "DEVISE", "TARGETCURRENCY"],
    ),
    (Col::Status, &["STATUS", "STATE", "INFO"]),
    (
        Col::Balance,
        &[
            "SALDONACHBUCHUNG",
            "SALDO",
            "KONTOSTAND",
            "BALANCE",
            "SOLDE",
        ],
    ),
    (
        Col::Reference,
        &[
            "KUNDENREFERENZENDTOEND",
            "ENDTOENDREFERENZ",
            "KUNDENREFERENZ",
        ],
    ),
    (
        Col::Own,
        &[
            "AUFTRAGSKONTO",
            "IBANAUFTRAGSKONTO",
            "IBANAUFTRAGGEBERKONTO",
        ],
    ),
];

struct Table {
    head: usize,
    cols: Vec<(Col, usize)>,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn get(&self, c: Col) -> Option<usize> {
        self.cols.iter().find(|x| x.0 == c).map(|x| x.1)
    }
}

fn split(t: &str, d: u8, most: usize) -> Vec<Vec<String>> {
    csv::ReaderBuilder::new()
        .delimiter(d)
        .has_headers(false)
        .flexible(true)
        .from_reader(t.as_bytes())
        .records()
        .filter_map(Result::ok)
        .take(most)
        .map(|r| r.iter().map(|c| c.trim().to_owned()).collect())
        .collect()
}

fn columns(row: &[String]) -> Vec<(Col, usize)> {
    let keys: Vec<String> = row.iter().map(|c| fold(c)).collect();
    let mut out: Vec<(Col, usize)> = vec![];
    for (c, names) in NAMES {
        let mut hit = names.iter().find_map(|n| keys.iter().position(|k| k == n));
        // ING has a currency for the amount and one for the balance.
        if *c == Col::Currency
            && let Some(a) = out.iter().find(|x| x.0 == Col::Amount).map(|x| x.1)
            && let Some(i) = (a + 1..keys.len()).find(|i| names.contains(&keys[*i].as_str()))
        {
            hit = Some(i);
        }
        if let Some(i) = hit
            && !out.iter().any(|x| x.1 == i)
        {
            out.push((*c, i));
        }
    }
    out
}

fn table(t: &str, most: usize) -> Option<Table> {
    // The separator is the one that makes a line with the most known names.
    let mut best: Option<(usize, u8, usize)> = None;
    for d in *b";,\t|" {
        for (i, r) in split(t, d, 40).iter().enumerate() {
            let c = columns(r);
            let has = |k: Col| c.iter().any(|x| x.0 == k);
            let ok = has(Col::Date) && (has(Col::Amount) || (has(Col::In) && has(Col::Out)));
            if ok && best.is_none_or(|b| c.len() > b.0) {
                best = Some((c.len(), d, i));
            }
        }
    }
    let (_, d, head) = best?;
    let rows = split(t, d, most);
    let cols = columns(rows.get(head)?);
    Some(Table { head, cols, rows })
}

pub fn looks_like(t: &str) -> bool {
    table(t, 41).is_some()
}

/// Which character marks the decimals, by the evidence of all amounts together.
fn decimal_mark<'a>(cells: impl Iterator<Item = &'a str>) -> char {
    let (mut comma, mut point) = (0, 0);
    for c in cells {
        let c = c.trim_end_matches(|c: char| !c.is_ascii_digit());
        match (c.rfind(','), c.rfind('.')) {
            (Some(a), Some(b)) if a > b => comma += 4,
            (Some(_), Some(_)) => point += 4,
            (Some(a), None) => comma += if c.len() - a == 4 { -1 } else { 2 },
            (None, Some(b)) => point += if c.len() - b == 4 { -1 } else { 2 },
            _ => {}
        }
    }
    if point > comma { '.' } else { ',' }
}

fn number(s: &str, mark: char) -> Option<Decimal> {
    let mut neg = false;
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '-' | '\u{2212}' | '\u{2013}' => neg = true,
            '0'..='9' => out.push(c),
            c if c == mark => out.push('.'),
            '.' | ',' | '\'' | '’' | '+' | '€' | '$' | '£' => {}
            c if c.is_whitespace() || c.is_alphabetic() => {}
            _ => return None,
        }
    }
    if !out.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    parse(&out).map(|d| if neg { -d } else { d })
}

/// Whether slashes mean month first, by the evidence of all dates together.
fn month_first<'a>(cells: impl Iterator<Item = &'a str>) -> bool {
    let mut us = false;
    for c in cells {
        let mut p = c.split('/').map(|x| x.parse::<u32>().unwrap_or(0));
        if let (Some(a), Some(b)) = (p.next(), p.next()) {
            if a > 12 {
                return false;
            }
            us |= b > 12;
        }
    }
    us
}

fn date(s: &str, us: bool) -> Option<Date> {
    let s = s.trim();
    if s.get(4..5) == Some("-") {
        return s
            .get(..10)?
            .parse::<Date>()
            .ok()
            .and_then(|d| ymd(d.year(), d.month(), d.day()));
    }
    let s = s.split([' ', 'T']).next()?;
    let p: Vec<i16> = s
        .split(['.', '/', '-'])
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let [a, b, y] = p[..] else { return None };
    let (d, m) = if us { (b, a) } else { (a, b) };
    let y = if y < 100 { y + 2000 } else { y };
    ymd(y, i8::try_from(m).ok()?, i8::try_from(d).ok()?)
}

pub fn read(t: &str) -> Result<Statement, String> {
    let Some(tab) = table(t, usize::MAX) else {
        return Err(super::NOT_A_STATEMENT.into());
    };
    let cell = |r: &[String], c: Col| -> String {
        tab.get(c)
            .and_then(|i| r.get(i))
            .cloned()
            .unwrap_or_default()
    };
    let body = &tab.rows[tab.head + 1..];
    let money = [Col::Amount, Col::In, Col::Out, Col::Balance];
    let of = |c: Col| {
        let i = tab.get(c);
        body.iter()
            .filter_map(move |r| r.get(i?))
            .map(String::as_str)
    };
    let mark = decimal_mark(money.into_iter().flat_map(of));
    let us = month_first(of(Col::Date));
    let mut out = Statement {
        format: "CSV",
        ..Statement::default()
    };
    // The account is often named above the table.
    out.account = tab.rows[..tab.head]
        .iter()
        .flatten()
        .flat_map(|c| c.split('/').map(iban::clean).collect::<Vec<_>>())
        .find(|c| iban::is_valid(c))
        .unwrap_or_default();
    let mut balances: Vec<(Decimal, Decimal)> = vec![];
    for (i, r) in body.iter().enumerate() {
        if r.iter().all(String::is_empty) {
            continue;
        }
        let when = date(&cell(r, Col::Date), us);
        let mut amount = if tab.get(Col::Amount).is_some() {
            number(&cell(r, Col::Amount), mark)
        } else {
            let (a, b) = (
                number(&cell(r, Col::In), mark),
                number(&cell(r, Col::Out), mark),
            );
            (a.is_some() || b.is_some())
                .then(|| a.unwrap_or_default().abs() - b.unwrap_or_default().abs())
        };
        if ["S", "SOLL", "D"].contains(&fold(&cell(r, Col::Sign)).as_str()) {
            amount = amount.map(|a| -a.abs());
        }
        let (Some(when), Some(amount)) = (when, amount) else {
            // Rows without both are totals and remarks, unless one of the two is there.
            if when.is_some() || (amount.is_some() && r.len() > tab.cols.len() / 2) {
                out.skipped.push(Skipped {
                    place: format!("Row {}", tab.head + i + 2),
                    why: if when.is_none() {
                        "No date".into()
                    } else {
                        "No amount".into()
                    },
                });
            }
            continue;
        };
        let status = fold(&cell(r, Col::Status));
        if [
            "VORGEMERKT",
            "PENDING",
            "REVERTED",
            "DECLINED",
            "CANCELLED",
            "OFFEN",
        ]
        .iter()
        .any(|w| status.contains(w))
        {
            out.skipped.push(Skipped {
                place: format!("Row {}", tab.head + i + 2),
                why: "Not booked by the bank yet".into(),
            });
            continue;
        }
        let mut name = cell(r, Col::Name);
        if name.is_empty() {
            name = cell(
                r,
                if amount.is_sign_negative() {
                    Col::Payee
                } else {
                    Col::Payer
                },
            );
        }
        let (mut purpose, reference) = sepa_fields(&cell(r, Col::Purpose));
        if purpose.is_empty() {
            purpose = cell(r, Col::Kind);
        }
        let own = iban::clean(&cell(r, Col::Own));
        if out.account.is_empty() && iban::is_valid(&own) {
            out.account = own;
        }
        let currency = cell(r, Col::Currency);
        if out.currency.is_empty() {
            out.currency.clone_from(&currency);
        }
        if let Some(b) = number(&cell(r, Col::Balance), mark) {
            balances.push((amount, b));
        }
        let given = cell(r, Col::Reference);
        out.entries.push(
            Entry {
                date: when.to_string(),
                value_date: date(&cell(r, Col::Value), us)
                    .map(|d| d.to_string())
                    .unwrap_or_default(),
                amount: Dec(amount),
                currency,
                name,
                iban: cell(r, Col::Iban),
                purpose,
                reference: if given.is_empty() { reference } else { given },
            }
            .tidy(),
        );
    }
    if out.currency.is_empty() {
        out.currency = "EUR".into();
    }
    // A running balance proves the file complete, whichever way it is sorted.
    if balances.len() == out.entries.len()
        && let (Some(a), Some(z)) = (balances.first(), balances.last())
    {
        let up = balances.windows(2).all(|w| w[0].1 + w[1].0 == w[1].1);
        let down = balances.windows(2).all(|w| w[1].1 + w[0].0 == w[0].1);
        if up {
            (out.opening, out.closing) = (Some(a.1 - a.0), Some(z.1));
        } else if down {
            (out.opening, out.closing) = (Some(z.1 - z.0), Some(a.1));
        }
    }
    if out.entries.is_empty() {
        return Err("This statement holds no booked movements. Choose a longer period.".into());
    }
    Ok(out)
}
