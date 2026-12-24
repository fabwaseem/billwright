// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! IBAN structure and checksum (ISO 13616, mod 97).

pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

pub fn is_valid(s: &str) -> bool {
    let s = clean(s);
    let b = s.as_bytes();
    if !(15..=34).contains(&b.len())
        || !b[..2].iter().all(u8::is_ascii_uppercase)
        || !b[2..4].iter().all(u8::is_ascii_digit)
        || !b.iter().all(u8::is_ascii_alphanumeric)
    {
        return false;
    }
    let rem = b[4..].iter().chain(&b[..4]).fold(0u32, |r, &c| {
        if c.is_ascii_digit() {
            (r * 10 + u32::from(c - b'0')) % 97
        } else {
            (r * 100 + u32::from(c - b'A') + 10) % 97
        }
    });
    rem == 1
}

/// Groups of four, the way it is printed.
pub fn pretty(s: &str) -> String {
    let c: Vec<char> = clean(s).chars().collect();
    c.chunks(4)
        .map(|g| g.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_the_checksum() {
        // Published example IBANs from the SWIFT registry.
        for ok in [
            "DE89 3704 0044 0532 0130 00",
            "FR1420041010050500013M02606",
            "GB29NWBK60161331926819",
            "AT611904300234573201",
        ] {
            assert!(is_valid(ok), "{ok}");
        }
        for bad in [
            "DE88370400440532013000",
            "",
            "DE",
            "ÄÖ12345678901234",
            "1234567890123456",
        ] {
            assert!(!is_valid(bad), "{bad}");
        }
        assert_eq!(
            pretty("de89370400440532013000"),
            "DE89 3704 0044 0532 0130 00"
        );
    }
}
