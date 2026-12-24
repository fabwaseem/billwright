// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! EPC069-12 "Quick Response Code: Guidelines to Enable Data Capture for the
//! Initiation of a SEPA Credit Transfer", version 002.

use super::{doc::*, iban, money};
use rust_decimal::Decimal;

fn cut(s: &str, max: usize) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

/// The text to encode, or the reason there cannot be a code.
pub fn payload(d: &Document, amount: Decimal) -> Result<String, &'static str> {
    if !matches!(d.kind, DocKind::Invoice | DocKind::Deposit) {
        return Err("Only invoices carry a payment code.");
    }
    if d.currency != "EUR" {
        return Err("The payment code works for euro invoices only.");
    }
    if !iban::is_valid(&d.bank.iban) {
        return Err("Add a valid IBAN to print a payment code.");
    }
    let max = Decimal::new(99_999_999_999, 2);
    if amount < Decimal::new(1, 2) || amount > max {
        return Err("A payment code needs an amount between 0.01 and 999,999,999.99 euros.");
    }
    let name = if d.bank.account_name.trim().is_empty() {
        &d.seller.name
    } else {
        &d.bank.account_name
    };
    if name.trim().is_empty() {
        return Err("Add an account holder to print a payment code.");
    }
    let text = [
        "BCD".into(),
        "002".into(),
        "1".into(),
        "SCT".into(),
        iban::clean(&d.bank.bic),
        cut(name, 70),
        iban::clean(&d.bank.iban),
        format!("EUR{}", money::amount(amount)),
        String::new(),
        String::new(),
        cut(&d.number, 140),
    ]
    .join("\n");
    if text.len() > 331 {
        Err("The payment details are too long for a payment code.")
    } else {
        Ok(text)
    }
}

/// Module matrix, `true` is dark. Error correction M and at most version 13, as EPC requires.
pub fn matrix(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::M).ok()?;
    if let qrcode::Version::Normal(v) = code.version()
        && v > 13
    {
        return None;
    }
    let w = code.width();
    Some((
        w,
        code.to_colors()
            .into_iter()
            .map(|c| c == qrcode::Color::Dark)
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Document {
        let mut d = Document {
            number: "RE-2026-0012".into(),
            ..Document::default()
        };
        d.seller.name = "Atelier Morgenrot".into();
        d.bank.iban = "DE89 3704 0044 0532 0130 00".into();
        d.bank.bic = "BEISDEFFXXX".into();
        d
    }

    #[test]
    fn exact_payload() {
        assert_eq!(
            payload(&doc(), Decimal::new(119000, 2)).unwrap(),
            "BCD\n002\n1\nSCT\nBEISDEFFXXX\nAtelier Morgenrot\nDE89370400440532013000\nEUR1190.00\n\n\nRE-2026-0012"
        );
    }

    #[test]
    fn refuses_what_banks_would_refuse() {
        let ok = Decimal::ONE;
        let mut d = doc();
        d.currency = "CHF".into();
        assert!(payload(&d, ok).is_err());
        let mut d = doc();
        d.bank.iban = "DE00".into();
        assert!(payload(&d, ok).is_err());
        assert!(payload(&doc(), Decimal::ZERO).is_err());
        let mut d = doc();
        d.kind = DocKind::CreditNote;
        assert!(payload(&d, ok).is_err());
    }

    #[test]
    fn fits_a_code() {
        let mut d = doc();
        d.seller.name = "Ü".repeat(90);
        let (w, m) = matrix(&payload(&d, Decimal::ONE).unwrap()).unwrap();
        assert_eq!(m.len(), w * w);
        assert!(m[0] && w <= 69);
    }
}
