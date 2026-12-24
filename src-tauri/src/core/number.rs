// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Number patterns such as `RE-{YYYY}-{NNNN}`. Each filled-in pattern is its own
//! series, so a new year or a changed pattern starts counting again.

use jiff::civil::Date;

/// Check a pattern typed by the user.
pub fn check(pattern: &str) -> Result<(), String> {
    let digits = digits(pattern);
    if digits.is_none() {
        return Err("The number pattern needs a counter such as {NNNN}.".into());
    }
    let rest = fill(pattern).replace("\u{1}", "");
    if rest.contains(['{', '}']) {
        return Err(
            "The number pattern can only use {YYYY}, {YY}, {MM} and one counter such as {NNNN}."
                .into(),
        );
    }
    if rest
        .chars()
        .any(|c| !(c.is_ascii_alphanumeric() || "-/._ ".contains(c)))
    {
        return Err("Use only letters, digits, spaces and - / . _ in the number pattern.".into());
    }
    if pattern.len() > 40 {
        return Err("The number pattern is too long.".into());
    }
    Ok(())
}

fn digits(p: &str) -> Option<(usize, usize)> {
    let mut found = None;
    let mut from = 0;
    while let Some(a) = p[from..].find("{N") {
        let a = from + a;
        let z = a + p[a..].find('}')?;
        if !p[a + 1..z].bytes().all(|b| b == b'N') || found.is_some() {
            return None;
        }
        found = Some((a, z));
        from = z;
    }
    found
}

fn fill(p: &str) -> String {
    let s = p
        .replace("{YYYY}", "2026")
        .replace("{YY}", "26")
        .replace("{MM}", "01");
    match digits(&s) {
        Some((a, z)) => format!("{}\u{1}{}", &s[..a], &s[z + 1..]),
        None => s,
    }
}

/// The series a date falls in: the pattern with everything but the counter filled in.
pub fn series(pattern: &str, date: Date) -> String {
    pattern
        .replace("{YYYY}", &format!("{:04}", date.year()))
        .replace("{YY}", &format!("{:02}", date.year() % 100))
        .replace("{MM}", &format!("{:02}", date.month()))
}

/// Put a counter value into a series.
pub fn number(series: &str, n: i64) -> String {
    match digits(series) {
        Some((a, z)) => format!(
            "{}{:0w$}{}",
            &series[..a],
            n,
            &series[z + 1..],
            w = z - a - 1
        ),
        None => format!("{series}{n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn fills_patterns() {
        let s = series("RE-{YYYY}-{NNNN}", date(2026, 3, 9));
        assert_eq!(s, "RE-2026-{NNNN}");
        assert_eq!(number(&s, 7), "RE-2026-0007");
        assert_eq!(number(&s, 12345), "RE-2026-12345");
        assert_eq!(
            number(&series("{YY}{MM}/{NN}", date(2027, 11, 1)), 3),
            "2711/03"
        );
    }

    #[test]
    fn a_new_year_is_a_new_series() {
        let p = "RE-{YYYY}-{NNNN}";
        assert_ne!(series(p, date(2026, 12, 31)), series(p, date(2027, 1, 1)));
        assert_eq!(
            series("R{NNN}", date(2026, 12, 31)),
            series("R{NNN}", date(2027, 1, 1))
        );
    }

    #[test]
    fn refuses_bad_patterns() {
        for bad in [
            "RE-2026",
            "{NN}{NN}",
            "{NXN}",
            "{DD}-{NN}",
            "RE<{NN}",
            "{NN",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
        for good in ["{N}", "RE-{YYYY}-{NNNN}", "INV {YY}/{MM}.{NNN}"] {
            assert!(check(good).is_ok(), "{good}");
        }
    }
}
