// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Decimal money arithmetic. No floating point is used anywhere in the tax path.

use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::str::FromStr;

/// A decimal that crosses IPC and storage as a plain string such as `"1234.50"`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug, Hash, specta::Type)]
#[specta(transparent)]
pub struct Dec(#[specta(type = String)] pub Decimal);

impl Serialize for Dec {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for Dec {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        parse(&s).map(Dec).ok_or_else(|| {
            serde::de::Error::custom(format!("“{s}” is not a number Billwright can use"))
        })
    }
}

/// Largest magnitude accepted from the user, so products of two inputs never overflow.
const LIMIT: i64 = 1_000_000_000_000;

/// Parse a plain decimal with a point as separator. An empty string counts as zero.
pub fn parse(s: &str) -> Option<Decimal> {
    let t = s.trim();
    if t.is_empty() {
        return Some(Decimal::ZERO);
    }
    let valid = t
        .strip_prefix('-')
        .unwrap_or(t)
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.');
    if !valid {
        return None;
    }
    let d = Decimal::from_str(t).ok()?;
    (d.abs() <= Decimal::from(LIMIT) && d.scale() <= 10).then_some(d)
}

/// Commercial rounding: half away from zero, to two decimals.
pub fn round2(d: Decimal) -> Decimal {
    let mut r = d.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    r.rescale(2);
    if r.is_zero() {
        r.set_sign_positive(true);
    }
    r
}

pub fn percent_of(base: Decimal, percent: Decimal) -> Decimal {
    round2(base * percent / Decimal::ONE_HUNDRED)
}

/// Exactly two decimals, point separated, as the XML amount type wants it.
pub fn amount(d: Decimal) -> String {
    round2(d).to_string()
}

/// Trailing zeros removed, for quantities, prices and rates.
pub fn plain(d: Decimal) -> String {
    d.normalize().to_string()
}

/// Group digits for a document language.
pub fn format(d: Decimal, decimals: u32, lang: super::doc::Lang) -> String {
    let mut r = d.round_dp_with_strategy(decimals, RoundingStrategy::MidpointAwayFromZero);
    r.rescale(decimals);
    let s = r.abs().to_string();
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let (group, point) = match lang {
        super::doc::Lang::En => (",", "."),
        super::doc::Lang::De => (".", ","),
        super::doc::Lang::Fr => ("\u{00a0}", ","),
    };
    let mut out = String::new();
    if r.is_sign_negative() && !r.is_zero() {
        out.push('\u{2212}');
    }
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push_str(group);
        }
        out.push(c);
    }
    if !frac.is_empty() {
        out.push_str(point);
        out.push_str(frac);
    }
    out
}

/// As many decimals as the value carries, but at least `min`.
pub fn format_min(d: Decimal, min: u32, lang: super::doc::Lang) -> String {
    format(d, d.normalize().scale().max(min), lang)
}

#[cfg(test)]
mod tests {
    use super::super::doc::Lang;
    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn rounds_half_away_from_zero() {
        for (i, o) in [
            ("1.005", "1.01"),
            ("2.345", "2.35"),
            ("-1.005", "-1.01"),
            ("0.004", "0.00"),
            ("-0.004", "0.00"),
            ("2.675", "2.68"),
        ] {
            assert_eq!(amount(d(i)), o, "{i}");
        }
    }

    #[test]
    fn rejects_junk() {
        for s in ["1,5", "1e5", "abc", "--1", "1.2.3", "9999999999999", "NaN"] {
            assert!(parse(s).is_none(), "{s}");
        }
        assert_eq!(parse(" 12.50 "), Some(d("12.50")));
        assert_eq!(parse(""), Some(Decimal::ZERO));
    }

    #[test]
    fn formats_per_language() {
        assert_eq!(format(d("1234567.5"), 2, Lang::En), "1,234,567.50");
        assert_eq!(format(d("1234567.5"), 2, Lang::De), "1.234.567,50");
        assert_eq!(format(d("-1234.5"), 2, Lang::Fr), "\u{2212}1\u{a0}234,50");
        assert_eq!(format_min(d("0.0125"), 2, Lang::De), "0,0125");
        assert_eq!(format_min(d("7.50"), 0, Lang::De), "7,5");
    }
}
