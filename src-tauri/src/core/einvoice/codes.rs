// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Code lists as referenced by the CEN validation artefacts 1.3.17.

use serde::Deserialize;
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Raw {
    document_types: String,
    currencies: String,
    countries: String,
    payment_means: String,
    vat_categories: String,
    allowance_reasons: String,
    charge_reasons: String,
    vatex: String,
    units: String,
    eas: String,
    icd: String,
}

type Set = HashSet<String>;

#[derive(Default)]
pub struct Codes {
    pub document_types: Set,
    pub currencies: Set,
    pub countries: Set,
    pub payment_means: Set,
    pub vat_categories: Set,
    pub allowance_reasons: Set,
    pub charge_reasons: Set,
    pub vatex: Set,
    pub units: Set,
    pub eas: Set,
    pub icd: Set,
}

pub static CODES: LazyLock<Codes> = LazyLock::new(|| {
    let set = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Set>();
    serde_json::from_str::<Raw>(include_str!("../../../assets/codelists/en16931.json"))
        .map(|r| Codes {
            document_types: set(&r.document_types),
            currencies: set(&r.currencies),
            countries: set(&r.countries),
            payment_means: set(&r.payment_means),
            vat_categories: set(&r.vat_categories),
            allowance_reasons: set(&r.allowance_reasons),
            charge_reasons: set(&r.charge_reasons),
            vatex: set(&r.vatex),
            units: set(&r.units),
            eas: set(&r.eas),
            icd: set(&r.icd),
        })
        .unwrap_or_default()
});

#[cfg(test)]
mod tests {
    #[test]
    fn lists_are_loaded() {
        let c = &super::CODES;
        assert!(c.units.len() > 2000 && c.units.contains("HUR") && c.units.contains("C62"));
        assert!(c.countries.contains("DE") && c.eas.contains("EM") && c.eas.contains("0204"));
        assert!(c.document_types.contains("386") && c.vatex.contains("VATEX-FR-FRANCHISE"));
    }
}
