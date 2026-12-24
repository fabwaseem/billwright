// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Reads what matters from the text of a receipt: who, when, how much, how much VAT.
//! It is a reading aid. The user sees the picture beside the numbers before booking.

use super::bank::fold;
use super::money::{Dec, percent_of, round2};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Guess {
    pub supplier: String,
    pub date: String,
    pub reference: String,
    pub gross: Dec,
    pub net: Dec,
    pub vat: Dec,
    pub vat_rate: Dec,
    /// Every amount on the paper, to find the bank movement by.
    pub amounts: Vec<Dec>,
    pub iban: String,
}

/// Amounts with two decimals, in either notation, with where they start.
fn amounts(line: &str) -> Vec<Decimal> {
    let c: Vec<char> = line.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < c.len()
            && (c[i].is_ascii_digit()
                || ([',', '.', '\'', '’', ' ', '\u{a0}'].contains(&c[i])
                    && c.get(i + 1).is_some_and(char::is_ascii_digit)
                    && group_ok(&c, i)))
        {
            i += 1;
        }
        // Dates, times, percentages, phone numbers and IBANs are not amounts.
        let before = start.checked_sub(1).map(|p| c[p]);
        let after = c[i..].iter().find(|x| !x.is_whitespace());
        if before.is_some_and(|b| b.is_ascii_digit() || "./:,".contains(b))
            || after == Some(&'%')
            || c.get(i).is_some_and(|x| {
                ".:/".contains(*x) && c.get(i + 1).is_some_and(char::is_ascii_digit)
            })
        {
            continue;
        }
        let t: String = c[start..i].iter().collect();
        let Some(p) = t.rfind([',', '.']) else {
            continue;
        };
        if t.len() - p != 3 {
            continue;
        }
        // Groups of three with one mark throughout, and another one before the cents.
        let marks: Vec<char> = t[..p].chars().filter(|x| !x.is_ascii_digit()).collect();
        let groups: Vec<&str> = t[..p].split(|x: char| !x.is_ascii_digit()).collect();
        if marks.first().is_some_and(|m| {
            t[p..].starts_with(*m) || marks.iter().any(|x| x != m) || groups[0].len() > 3
        }) || groups[1..].iter().any(|g| g.len() != 3)
        {
            continue;
        }
        let whole: String = t[..p].chars().filter(char::is_ascii_digit).collect();
        if whole.is_empty() || whole.len() > 8 {
            continue;
        }
        if let Some(d) = super::money::parse(&format!("{whole}.{}", &t[p + 1..])) {
            out.push(d);
        }
    }
    out
}

/// Whether the separator at `i` belongs to a number: a decimal mark before two digits, or
/// a group of three.
fn group_ok(c: &[char], i: usize) -> bool {
    let run = c[i + 1..].iter().take_while(|x| x.is_ascii_digit()).count();
    match c[i] {
        ',' | '.' => run == 2 || run == 3,
        _ => run == 3 && c[i + 1..].get(3).is_some_and(|x| [',', '.'].contains(x)),
    }
}

const MONTHS: [[&str; 3]; 12] = [
    ["JAN", "JANV", "JAENNER"],
    ["FEB", "FEV", "FEBR"],
    ["MAR", "MAERZ", "MRZ"],
    ["APR", "AVR", "APRIL"],
    ["MAY", "MAI", "MAY"],
    ["JUN", "JUIN", "JUNI"],
    ["JUL", "JUIL", "JULI"],
    ["AUG", "AOUT", "AUG"],
    ["SEP", "SEPT", "SEP"],
    ["OCT", "OKT", "OKT"],
    ["NOV", "NOV", "NOV"],
    ["DEC", "DEZ", "DEC"],
];

fn dates(line: &str) -> Vec<Date> {
    let mut out = vec![];
    let make = |y: i32, m: i32, d: i32| {
        let y = if y < 100 { y + 2000 } else { y };
        Date::new(
            i16::try_from(y).ok()?,
            i8::try_from(m).ok()?,
            i8::try_from(d).ok()?,
        )
        .ok()
        .filter(|d| (2000..=2100).contains(&d.year()))
    };
    // 05.11.2026, 5/11/26, 2026-11-05
    for w in line.split(|c: char| !(c.is_ascii_digit() || "./-".contains(c))) {
        let p: Vec<i32> = w
            .split(['.', '/', '-'])
            .filter(|x| !x.is_empty())
            .filter_map(|x| x.parse().ok())
            .collect();
        if let [a, b, c] = p[..] {
            let d = if a > 1999 {
                make(a, b, c)
            } else {
                make(c, b, a).filter(|_| c > 99 || w.contains('.') || w.contains('/'))
            };
            out.extend(d);
        }
    }
    // 5. November 2026, Nov 5, 2026
    let words: Vec<String> = line
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(fold)
        .collect();
    for (i, w) in words.iter().enumerate() {
        let Some(m) = MONTHS.iter().position(|n| {
            w.len() >= 3
                && n.iter()
                    .any(|x| w == x || (w.len() > 3 && w.starts_with(x)))
        }) else {
            continue;
        };
        let num = |j: Option<usize>| -> Option<i32> { words.get(j?)?.parse().ok() };
        let m = m as i32 + 1;
        let year = num(Some(i + 1)).filter(|y| *y > 1999);
        if let (Some(d), Some(y)) = (num(i.checked_sub(1)), year) {
            out.extend(make(y, m, d));
        } else if let (Some(d), Some(y)) = (num(Some(i + 1)), num(Some(i + 2))) {
            out.extend(make(y, m, d));
        }
    }
    out
}

/// From strong to weak.
const TOTAL: [&[&str]; 3] = [
    &[
        "RECHNUNGSBETRAG",
        "ENDBETRAG",
        "GESAMTBETRAG",
        "ZAHLBETRAG",
        "ZUZAHLEN",
        "GESAMTSUMME",
        "BRUTTOBETRAG",
        "SUMMEBRUTTO",
        "GESAMTBRUTTO",
        "AMOUNTDUE",
        "GRANDTOTAL",
        "TOTALDUE",
        "AMOUNTPAID",
        "TOTALTTC",
        "MONTANTTTC",
        "NETAPAYER",
    ],
    &["GESAMT", "SUMME", "TOTAL", "BRUTTO", "BETRAG"],
    &["EUR"],
];
const NOT_TOTAL: &[&str] = &[
    "NETTO",
    "ZWISCHENSUMME",
    "SUBTOTAL",
    "SOUSTOTAL",
    "MWST",
    "UST",
    "TVA",
    "VAT",
    "TAX",
    "GEGEBEN",
    "RUECKGELD",
    "TOTALHT",
    "BAR",
];

pub fn read(text: &str, own_name: &str, suppliers: &[String], today: Date) -> Guess {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(600)
        .collect();
    let folded: Vec<String> = lines.iter().map(|l| fold(l)).collect();
    let found: Vec<Vec<Decimal>> = lines.iter().map(|l| amounts(l)).collect();
    let mut g = Guess::default();
    let mut all: Vec<Decimal> = found.iter().flatten().copied().collect();

    // The total: beside its word, or on the next line when columns fell apart.
    let mut gross = None;
    for words in TOTAL {
        let mut best: Option<Decimal> = None;
        for (i, f) in folded.iter().enumerate() {
            if !words.iter().any(|w| f.contains(w))
                || (NOT_TOTAL.iter().any(|w| f.contains(w))
                    && ![
                        "BRUTTO",
                        "INKL",
                        "INCL",
                        "TTC",
                        "ENDBETRAG",
                        "RECHNUNGSBETRAG",
                    ]
                    .iter()
                    .any(|w| f.contains(w)))
            {
                continue;
            }
            let here = found[i].iter().max().or_else(|| {
                found[i + 1..]
                    .iter()
                    .take(2)
                    .find(|x| !x.is_empty())
                    .and_then(|x| x.iter().max())
            });
            best = best.max(here.copied());
        }
        if best.is_some_and(|b| b > Decimal::ZERO) {
            gross = best;
            break;
        }
    }
    let gross = gross
        .or_else(|| all.iter().max().copied())
        .unwrap_or_default();

    // The VAT: an amount that fits the total at a real rate, or two amounts that add up.
    let has = |d: Decimal| all.contains(&d);
    let mut split = None;
    for r in [190, 70, 200, 100, 55, 210, 130] {
        let rate = Decimal::new(r, 1);
        let net = round2(gross * Decimal::ONE_HUNDRED / (Decimal::ONE_HUNDRED + rate));
        for off in [0i64, 1, -1] {
            let net = net + Decimal::new(off, 2);
            let vat = gross - net;
            if gross > Decimal::ONE
                && has(vat)
                && (percent_of(net, rate) - vat).abs() <= Decimal::new(1, 2)
            {
                split = split.or(Some((net, vat, rate)));
            }
        }
    }
    if split.is_none() {
        split = all
            .iter()
            .copied()
            .filter(|v| *v > Decimal::ZERO && *v * Decimal::from(4) < gross && has(gross - *v))
            // Two rates on one receipt: keep the exact sums and name the nearer rate.
            .find(|v| *v * Decimal::from(100) >= (gross - *v) * Decimal::from(5))
            .map(|v| {
                let net = gross - v;
                let pct = v * Decimal::ONE_HUNDRED / net;
                let rate = if pct > Decimal::from(13) { 19 } else { 7 };
                (net, v, Decimal::from(rate))
            });
    }
    let (net, vat, rate) = split.unwrap_or((gross, Decimal::ZERO, Decimal::ZERO));

    // The date: beside its word first, never one that lies ahead.
    let fits = |d: &Date| *d <= today;
    let mut when = None;
    for words in [
        &[
            "RECHNUNGSDATUM",
            "INVOICEDATE",
            "DATEDEFACTURE",
            "BELEGDATUM",
        ][..],
        &["DATUM", "DATE"][..],
    ] {
        when = when.or_else(|| {
            folded.iter().enumerate().find_map(|(i, f)| {
                words.iter().any(|w| f.contains(w)).then(|| {
                    dates(lines[i])
                        .into_iter()
                        .chain(lines.get(i + 1).map(|l| dates(l)).unwrap_or_default())
                        .find(fits)
                })?
            })
        });
    }
    let when = when.or_else(|| lines.iter().flat_map(|l| dates(l)).find(fits));

    g.reference = reference(&lines);
    g.supplier = supplier(&lines, &folded, own_name, suppliers);
    g.date = when.map(|d| d.to_string()).unwrap_or_default();
    g.iban = iban(&lines);
    g.gross = Dec(gross);
    g.net = Dec(net);
    g.vat = Dec(vat);
    g.vat_rate = Dec(rate.normalize());
    all.sort();
    all.dedup();
    all.reverse();
    all.truncate(40);
    g.amounts = all.into_iter().map(Dec).collect();
    g
}

fn iban(lines: &[&str]) -> String {
    for l in lines {
        let c: Vec<char> = l
            .chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_uppercase)
            .collect();
        for i in 0..c.len().saturating_sub(15) {
            if c[i].is_ascii_uppercase()
                && c[i + 1].is_ascii_uppercase()
                && c[i + 2].is_ascii_digit()
            {
                for n in [22, 27, 20, 18, 21, 24, 16] {
                    if let Some(s) = c.get(i..i + n) {
                        let s: String = s.iter().collect();
                        if super::iban::is_valid(&s) {
                            return s;
                        }
                    }
                }
            }
        }
    }
    String::new()
}

/// The word after "Invoice no." that holds a digit.
fn reference(lines: &[&str]) -> String {
    const LABELS: [&str; 12] = [
        "rechnungsnummer",
        "rechnungs-nr",
        "rechnungsnr",
        "rechnung nr",
        "rechnung-nr",
        "invoice number",
        "invoice no",
        "invoice #",
        "belegnummer",
        "beleg-nr",
        "facture n",
        "bon-nr",
    ];
    let good = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        (3..=40).contains(&w.len())
            && w.chars().any(|c| c.is_ascii_digit())
            && dates(w).is_empty()
            && amounts(w).is_empty()
    };
    for (i, l) in lines.iter().enumerate() {
        let low = l.to_lowercase();
        let Some((_, end)) = LABELS
            .iter()
            .find_map(|k| low.find(k).map(|p| (p, p + k.len())))
        else {
            continue;
        };
        let rest = low.get(end..).unwrap_or_default();
        // Take the original spelling when lowering kept the length.
        let rest = if low.len() == l.len() {
            l.get(end..).unwrap_or(rest)
        } else {
            rest
        };
        let next = lines.get(i + 1).copied().unwrap_or_default();
        if let Some(w) = rest
            .split_whitespace()
            .take(4)
            .chain(next.split_whitespace().take(2))
            .find(|w| good(w))
        {
            return w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
        }
    }
    String::new()
}

fn supplier(lines: &[&str], folded: &[String], own: &str, known: &[String]) -> String {
    let whole = folded.concat();
    // Someone paid before is the best guess there is.
    if let Some(k) = known
        .iter()
        .filter(|k| fold(k).len() >= 5 && whole.contains(&fold(k)))
        .max_by_key(|k| k.len())
    {
        return k.clone();
    }
    let own = fold(own);
    let mine = |f: &str| !own.is_empty() && f.contains(&own);
    let legal = [
        " GmbH",
        " AG",
        " KG",
        " e.K.",
        " UG",
        " OHG",
        " GbR",
        " SARL",
        " SAS",
        " Ltd",
        " Inc",
        " B.V.",
        " eG",
        " mbH",
        " Limited",
        " S.à r.l.",
    ];
    let clean = |l: &str| {
        let l = l.split([',', '|', '·', '•']).next().unwrap_or(l);
        l.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(80)
            .collect::<String>()
    };
    let ends = |l: &str| legal.iter().any(|x| l.contains(x));
    lines
        .iter()
        .zip(folded)
        .take(60)
        .find(|(l, f)| ends(l) && !mine(f))
        .or_else(|| {
            lines.iter().zip(folded).take(8).find(|(l, f)| {
                f.chars().filter(|c| c.is_alphabetic()).count() >= 4
                    && f.chars().filter(char::is_ascii_digit).count() * 3 < f.len()
                    && !mine(f)
                    && ![
                        "RECHNUNG",
                        "INVOICE",
                        "FACTURE",
                        "QUITTUNG",
                        "KASSENBON",
                        "RECEIPT",
                        "BELEG",
                    ]
                    .iter()
                    .any(|w| f.starts_with(w))
                    && !l.contains('@')
            })
        })
        .map(|(l, _)| clean(l))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn go(t: &str) -> Guess {
        read(
            t,
            "Atelier Morgenrot",
            &["Telekontor".into()],
            date(2026, 12, 24),
        )
    }

    #[test]
    fn a_plain_invoice() {
        let g = go(
            "Papierhaus Rautenstrauch GmbH, Mühlenkamp 88, 33330 Gütersloh\nAtelier Morgenrot\nLindenhof 4\nRechnungs-Nr. 88-1402 Datum 05.11.2026\nFällig bis 19.12.2027\nBütten 250 x 1,38 345,00\nSumme netto 1.363,50\nMwSt. 19 % 259,07\nRechnungsbetrag 1.622,57 EUR\nIBAN DE02 1203 0000 0000 2020 51",
        );
        assert_eq!(g.supplier, "Papierhaus Rautenstrauch GmbH");
        assert_eq!(g.date, "2026-11-05");
        assert_eq!(g.reference, "88-1402");
        assert_eq!(g.gross.0.to_string(), "1622.57");
        assert_eq!(g.net.0.to_string(), "1363.50");
        assert_eq!(g.vat_rate.0.to_string(), "19");
        assert_eq!(g.iban, "DE02120300000000202051");
    }

    #[test]
    fn a_till_receipt_with_two_rates() {
        let g = go(
            "Hofladen Atelierhaus\nBrot 4,50 B\nKerzen 11,90 A\nSUMME EUR 16,40\nBar 20,00\nRückgeld 3,60\nA 19,0% Netto 10,00 MwSt 1,90\nB 7,0% Netto 4,21 MwSt 0,29\n24.11.2026 12:31 Bon-Nr. 4471",
        );
        assert_eq!(g.supplier, "Hofladen Atelierhaus");
        assert_eq!(g.gross.0.to_string(), "16.40");
        assert_eq!(g.date, "2026-11-24");
        assert_eq!(g.reference, "4471");
    }

    #[test]
    fn an_english_one_with_columns_torn_apart() {
        let g = go(
            "Cloudbox Ireland Limited\nInvoice number\nINV-99121\nInvoice date Nov 3, 2026\nSubtotal\n$59.90\nVAT (0%)\n$0.00\nAmount due\n$59.90",
        );
        assert_eq!(g.supplier, "Cloudbox Ireland Limited");
        assert_eq!(g.reference, "INV-99121");
        assert_eq!(g.date, "2026-11-03");
        assert_eq!(g.gross.0.to_string(), "59.90");
        assert!(g.vat.0.is_zero());
    }

    #[test]
    fn someone_known_is_recognised_anywhere_in_the_text() {
        let g = go("Ihre Rechnung\nTELEKONTOR · Kundendienst\n49,99");
        assert_eq!(g.supplier, "Telekontor");
        assert_eq!(g.gross.0.to_string(), "49.99");
    }

    #[test]
    fn noise_is_not_money() {
        assert!(amounts("Tel. 0221.555.01 am 12.11.2026 um 12:30, 19,00 %").is_empty());
        let a: Vec<String> = amounts("1 234,50 und 1.234,50 und 1,234.50 -7.00 €")
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(a, ["1234.50", "1234.50", "1234.50", "7.00"]);
        assert_eq!(go("").gross.0, Decimal::ZERO);
    }
}
