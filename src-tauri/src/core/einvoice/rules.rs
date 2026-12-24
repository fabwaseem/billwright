// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! EN 16931 business rules and the XRechnung 3.0.2 additions, explained for people
//! who send invoices rather than people who write schemas.
//!
//! Rule numbers and conditions follow the CEN validation artefacts 1.3.17 and the
//! KoSIT XRechnung Schematron 2.6.0. `docs/COMPLIANCE.md` lists what is and is not covered.

use super::codes::CODES;
use super::model::*;
use crate::core::{iban, money};
use rust_decimal::Decimal;
use serde::Serialize;
use specta::Type;
use std::str::FromStr;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Type, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Which part of the document a finding belongs to, so the editor can jump there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Area {
    Document,
    Seller,
    Buyer,
    Lines,
    Totals,
    Vat,
    Payment,
    Delivery,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub rule: String,
    pub severity: Severity,
    pub area: Area,
    /// Line number as printed, when the finding is about one line.
    pub line: Option<String>,
    pub problem: String,
    pub fix: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub findings: Vec<Finding>,
    pub errors: u32,
    pub warnings: u32,
    /// Human name of the detected specification.
    pub specification: String,
    pub xrechnung: bool,
    /// How many separate rules were evaluated.
    pub rules_checked: u32,
}

/// Every rule this module evaluates. Tests make sure none is reported that is not listed.
pub const CORE_RULES: &[&str] = &[
    "BR-01",
    "BR-02",
    "BR-03",
    "BR-04",
    "BR-05",
    "BR-06",
    "BR-07",
    "BR-08",
    "BR-09",
    "BR-10",
    "BR-11",
    "BR-12",
    "BR-13",
    "BR-14",
    "BR-15",
    "BR-16",
    "BR-18",
    "BR-19",
    "BR-20",
    "BR-21",
    "BR-22",
    "BR-23",
    "BR-24",
    "BR-25",
    "BR-26",
    "BR-27",
    "BR-28",
    "BR-29",
    "BR-30",
    "BR-31",
    "BR-32",
    "BR-33",
    "BR-36",
    "BR-37",
    "BR-38",
    "BR-41",
    "BR-42",
    "BR-43",
    "BR-44",
    "BR-45",
    "BR-46",
    "BR-47",
    "BR-48",
    "BR-49",
    "BR-50",
    "BR-51",
    "BR-52",
    "BR-53",
    "BR-55",
    "BR-56",
    "BR-57",
    "BR-61",
    "BR-62",
    "BR-63",
    "BR-64",
    "BR-CO-03",
    "BR-CO-04",
    "BR-CO-09",
    "BR-CO-10",
    "BR-CO-11",
    "BR-CO-12",
    "BR-CO-13",
    "BR-CO-14",
    "BR-CO-15",
    "BR-CO-16",
    "BR-CO-17",
    "BR-CO-18",
    "BR-CO-19",
    "BR-CO-20",
    "BR-CO-25",
    "BR-CO-26",
    "BR-DEC-01",
    "BR-DEC-02",
    "BR-DEC-05",
    "BR-DEC-06",
    "BR-DEC-09",
    "BR-DEC-10",
    "BR-DEC-11",
    "BR-DEC-12",
    "BR-DEC-13",
    "BR-DEC-14",
    "BR-DEC-15",
    "BR-DEC-16",
    "BR-DEC-17",
    "BR-DEC-18",
    "BR-DEC-19",
    "BR-DEC-20",
    "BR-DEC-23",
    "BR-DEC-24",
    "BR-DEC-25",
    "BR-DEC-27",
    "BR-DEC-28",
    "BR-CL-01",
    "BR-CL-04",
    "BR-CL-05",
    "BR-CL-14",
    "BR-CL-16",
    "BR-CL-17",
    "BR-CL-18",
    "BR-CL-19",
    "BR-CL-20",
    "BR-CL-22",
    "BR-CL-23",
    "BR-CL-25",
];
pub const CATEGORY_RULES: &[&str] = &["01", "02", "03", "04", "05", "06", "07", "08", "09", "10"];
pub const EXTRA_CATEGORY_RULES: &[&str] = &[
    "BR-IC-11", "BR-IC-12", "BR-O-11", "BR-O-12", "BR-O-13", "BR-O-14",
];
pub const XR_RULES: &[&str] = &[
    "BR-DE-1",
    "BR-DE-2",
    "BR-DE-3",
    "BR-DE-4",
    "BR-DE-5",
    "BR-DE-6",
    "BR-DE-7",
    "BR-DE-8",
    "BR-DE-9",
    "BR-DE-10",
    "BR-DE-11",
    "BR-DE-14",
    "BR-DE-15",
    "BR-DE-16",
    "BR-DE-17",
    "BR-DE-18",
    "BR-DE-19",
    "BR-DE-20",
    "BR-DE-21",
    "BR-DE-22",
    "BR-TMP-2",
    "BR-DE-23-a",
    "BR-DE-23-b",
    "BR-DE-24-a",
    "BR-DE-24-b",
    "BR-DE-25-a",
    "BR-DE-25-b",
    "BR-DE-26",
    "BR-DE-27",
    "BR-DE-28",
    "BR-DE-30",
    "BR-DE-31",
    "BR-DE-TMP-32",
    "PEPPOL-EN16931-R001",
    "PEPPOL-EN16931-R005",
    "PEPPOL-EN16931-R010",
    "PEPPOL-EN16931-R020",
    "PEPPOL-EN16931-R040",
    "PEPPOL-EN16931-R041",
    "PEPPOL-EN16931-R042",
    "PEPPOL-EN16931-R046",
    "PEPPOL-EN16931-R055",
    "PEPPOL-EN16931-R061",
    "PEPPOL-EN16931-R110",
    "PEPPOL-EN16931-R111",
    "PEPPOL-EN16931-R120",
    "PEPPOL-EN16931-R121",
    "PEPPOL-EN16931-R130",
];

struct Check {
    out: Vec<Finding>,
}

impl Check {
    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        s: Severity,
        a: Area,
        line: Option<&str>,
        rule: &str,
        problem: String,
        fix: &str,
    ) {
        self.out.push(Finding {
            rule: rule.into(),
            severity: s,
            area: a,
            line: line.map(Into::into),
            problem,
            fix: fix.into(),
        });
    }
    fn need(&mut self, ok: bool, a: Area, rule: &str, problem: impl Into<String>, fix: &str) {
        if !ok {
            self.add(Severity::Error, a, None, rule, problem.into(), fix);
        }
    }
    fn warn(&mut self, ok: bool, a: Area, rule: &str, problem: impl Into<String>, fix: &str) {
        if !ok {
            self.add(Severity::Warning, a, None, rule, problem.into(), fix);
        }
    }
    fn line(&mut self, ok: bool, l: &str, rule: &str, problem: impl Into<String>, fix: &str) {
        if !ok {
            self.add(
                Severity::Error,
                Area::Lines,
                Some(l),
                rule,
                problem.into(),
                fix,
            );
        }
    }
    /// Read a number, reporting text that is not one and too many decimals.
    fn number(&mut self, v: &Txt, a: Area, what: &str, decimals: Option<&str>) -> Option<Decimal> {
        let s = v.as_deref()?.trim();
        let Some(d) = decimal(s) else {
            self.add(
                Severity::Error,
                a,
                None,
                "FORMAT",
                format!("{what} is “{s}”, which is not a number."),
                "Numbers in e-invoices use a point and no thousands separator, such as 1234.50.",
            );
            return None;
        };
        if let Some(rule) = decimals
            && s.split_once('.').is_some_and(|(_, f)| f.len() > 2)
        {
            self.add(
                Severity::Error,
                a,
                None,
                rule,
                format!("{what} is {s}, with more than two decimals."),
                "Round the amount to two decimals.",
            );
        }
        Some(d)
    }
}

fn decimal(s: &str) -> Option<Decimal> {
    let body = s.strip_prefix(['-', '+']).unwrap_or(s);
    let plain = !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let d = plain
        .then(|| Decimal::from_str(s.trim_start_matches('+')).ok())
        .flatten()?;
    // Bound the magnitude so later arithmetic cannot overflow on a hostile file.
    (d.abs() < Decimal::from(1_000_000_000_000_000_i64)).then_some(d.round_dp(18))
}

fn has(v: &Txt) -> bool {
    v.as_deref().is_some_and(|s| !s.trim().is_empty())
}
fn is(v: &Txt, s: &str) -> bool {
    v.as_deref() == Some(s)
}
fn or0(d: Option<Decimal>) -> Decimal {
    d.unwrap_or_default()
}
fn show(d: Decimal) -> String {
    money::amount(d)
}

pub fn is_date(s: &str) -> bool {
    s.len() == 10 && jiff::civil::Date::from_str(s).is_ok()
}

fn category_name(c: &str) -> &'static str {
    match c {
        "S" => "standard rated",
        "Z" => "zero rated",
        "E" => "exempt",
        "AE" => "reverse charge",
        "K" => "intra-EU supply",
        "G" => "export outside the EU",
        "O" => "not subject to VAT",
        "L" => "Canary Islands tax",
        "M" => "Ceuta and Melilla tax",
        _ => "unknown",
    }
}

fn category_prefix(c: &str) -> Option<&'static str> {
    Some(match c {
        "S" => "BR-S",
        "Z" => "BR-Z",
        "E" => "BR-E",
        "AE" => "BR-AE",
        "K" => "BR-IC",
        "G" => "BR-G",
        "O" => "BR-O",
        "L" => "BR-IG",
        "M" => "BR-IP",
        _ => return None,
    })
}

/// Validate. `force_xrechnung` applies the German rules even if the file does not claim them.
pub fn validate(e: &EInvoice, force_xrechnung: bool) -> Report {
    let spec = e.specification_id.as_deref().unwrap_or("").trim();
    let xr = force_xrechnung || spec.contains(":xrechnung_");
    let mut c = Check { out: vec![] };
    header(&mut c, e);
    parties(&mut c, e);
    lines(&mut c, e);
    totals(&mut c, e);
    vat(&mut c, e);
    payment(&mut c, e);
    if xr {
        xrechnung(&mut c, e, spec);
    }
    c.out.sort_by_key(|f| f.severity);
    let count = |s| c.out.iter().filter(|f| f.severity == s).count() as u32;
    let core = CORE_RULES.len() + 9 * CATEGORY_RULES.len() + EXTRA_CATEGORY_RULES.len();
    Report {
        errors: count(Severity::Error),
        warnings: count(Severity::Warning),
        specification: specification(spec),
        xrechnung: xr,
        rules_checked: (core + if xr { XR_RULES.len() } else { 0 }) as u32,
        findings: c.out,
    }
}

fn specification(id: &str) -> String {
    let version = |marker: &str| {
        id.split(marker)
            .nth(1)
            .map(|v| v.split('#').next().unwrap_or(v).to_owned())
    };
    match id {
        "" => "No specification named".into(),
        "urn:cen.eu:en16931:2017" => "EN 16931 (ZUGFeRD / Factur-X EN 16931)".into(),
        "urn:factur-x.eu:1p0:minimum" => "Factur-X MINIMUM".into(),
        "urn:factur-x.eu:1p0:basicwl" => "Factur-X BASIC WL".into(),
        s if s.contains("extension:xrechnung_") => {
            format!(
                "XRechnung Extension {}",
                version("extension:xrechnung_").unwrap_or_default()
            )
        }
        s if s.contains(":xrechnung_") => {
            format!("XRechnung {}", version(":xrechnung_").unwrap_or_default())
        }
        s if s.contains("factur-x.eu:1p0:basic") => "Factur-X BASIC".into(),
        s if s.contains("factur-x.eu:1p0:extended") => "Factur-X EXTENDED".into(),
        s if s.contains("peppol.eu:2017:poacc:billing:3.0") => "Peppol BIS Billing 3.0".into(),
        s => s.into(),
    }
}

fn header(c: &mut Check, e: &EInvoice) {
    use Area::Document as D;
    c.need(
        has(&e.specification_id),
        D,
        "BR-01",
        "The file does not say which e-invoice specification it follows.",
        "The sender’s software must fill the specification identifier (BT-24).",
    );
    c.need(
        has(&e.number),
        D,
        "BR-02",
        "There is no invoice number.",
        "Give the invoice a number.",
    );
    c.need(
        has(&e.issue_date),
        D,
        "BR-03",
        "There is no issue date.",
        "Set the date the invoice is issued.",
    );
    c.need(
        has(&e.type_code),
        D,
        "BR-04",
        "The document type is missing, so it could be an invoice or a credit note.",
        "The sender’s software must fill the type code (BT-3).",
    );
    c.need(
        has(&e.currency),
        D,
        "BR-05",
        "The invoice currency is missing.",
        "Choose a currency.",
    );
    for (v, what) in [
        (&e.issue_date, "issue date"),
        (&e.due_date, "due date"),
        (&e.tax_point_date, "tax point date"),
    ] {
        if let Some(d) = v {
            c.need(
                is_date(d),
                D,
                "FORMAT",
                format!("The {what} “{d}” is not a real date."),
                "Use a valid calendar date.",
            );
        }
    }
    if let Some(t) = &e.type_code {
        c.need(
            CODES.document_types.contains(t),
            D,
            "BR-CL-01",
            format!("“{t}” is not a known invoice type."),
            "Use 380 for an invoice, 381 for a credit note.",
        );
    }
    for (v, rule, what) in [
        (&e.currency, "BR-CL-04", "invoice"),
        (&e.tax_currency, "BR-CL-05", "VAT accounting"),
    ] {
        if let Some(x) = v {
            c.need(
                CODES.currencies.contains(x),
                D,
                rule,
                format!("The {what} currency “{x}” is not a currency code."),
                "Use a three-letter code such as EUR.",
            );
        }
    }
    c.need(
        !(has(&e.tax_point_date) && has(&e.tax_point_code)),
        D,
        "BR-CO-03",
        "The VAT point is given both as a date and as a rule.",
        "Keep only one of the two.",
    );
    if let Some(p) = &e.period
        && !has(&e.tax_point_code)
    {
        period(c, p, None);
    }
    for p in &e.preceding {
        c.need(
            has(&p.number),
            D,
            "BR-55",
            "A reference to an earlier invoice has no number.",
            "Add the number of the earlier invoice or remove the reference.",
        );
    }
    for a in &e.attachments {
        c.need(
            has(&a.id),
            D,
            "BR-52",
            "A supporting document has no reference.",
            "Give each attached document a reference.",
        );
    }
}

fn period(c: &mut Check, p: &Period, line: Option<&str>) {
    let (empty, order, a) = if line.is_some() {
        ("BR-CO-20", "BR-30", Area::Lines)
    } else {
        ("BR-CO-19", "BR-29", Area::Delivery)
    };
    if !has(&p.start) && !has(&p.end) {
        c.add(
            Severity::Error,
            a,
            line,
            empty,
            "The billing period has neither a start nor an end.".into(),
            "Fill at least one of the two dates.",
        );
    }
    if let (Some(s), Some(e)) = (&p.start, &p.end)
        && e < s
    {
        c.add(
            Severity::Error,
            a,
            line,
            order,
            format!("The billing period ends on {e}, before it starts on {s}."),
            "Swap or correct the two dates.",
        );
    }
}

fn country(c: &mut Check, a: Area, v: &Txt) {
    if let Some(x) = v {
        c.need(
            CODES.countries.contains(x),
            a,
            "BR-CL-14",
            format!("“{x}” is not a country code."),
            "Use the two-letter code, such as DE or FR.",
        );
    }
}

fn parties(c: &mut Check, e: &EInvoice) {
    let blank = EParty::default();
    let (s, b) = (
        e.seller.as_ref().unwrap_or(&blank),
        e.buyer.as_ref().unwrap_or(&blank),
    );
    c.need(
        has(&s.name),
        Area::Seller,
        "BR-06",
        "The seller has no name.",
        "Fill in the seller’s name.",
    );
    c.need(
        has(&b.name),
        Area::Buyer,
        "BR-07",
        "The buyer has no name.",
        "Fill in the buyer’s name.",
    );
    match &s.address {
        None => c.need(
            false,
            Area::Seller,
            "BR-08",
            "The seller’s address is missing.",
            "Add the seller’s address.",
        ),
        Some(a) => {
            c.need(
                has(&a.country),
                Area::Seller,
                "BR-09",
                "The seller’s address has no country.",
                "Choose the seller’s country.",
            );
            country(c, Area::Seller, &a.country);
        }
    }
    match &b.address {
        None => c.need(
            false,
            Area::Buyer,
            "BR-10",
            "The buyer’s address is missing.",
            "Add the buyer’s address.",
        ),
        Some(a) => {
            c.need(
                has(&a.country),
                Area::Buyer,
                "BR-11",
                "The buyer’s address has no country.",
                "Choose the buyer’s country.",
            );
            country(c, Area::Buyer, &a.country);
        }
    }
    if let Some(t) = &e.tax_representative {
        c.need(
            has(&t.name),
            Area::Seller,
            "BR-18",
            "The tax representative has no name.",
            "Add the name.",
        );
        c.need(
            t.address.is_some(),
            Area::Seller,
            "BR-19",
            "The tax representative has no address.",
            "Add the address.",
        );
        c.need(
            t.address.as_ref().is_none_or(|a| has(&a.country)),
            Area::Seller,
            "BR-20",
            "The tax representative’s address has no country.",
            "Add the country.",
        );
        c.need(
            has(&t.vat_id),
            Area::Seller,
            "BR-56",
            "The tax representative has no VAT ID.",
            "Add the VAT ID.",
        );
    }
    c.need(
        !s.ids.is_empty() || s.legal_id.is_some() || has(&s.vat_id),
        Area::Seller,
        "BR-CO-26",
        "The seller cannot be identified: there is no VAT ID, register number or seller number.",
        "Add a VAT ID, tax number or register number to your business details.",
    );
    let representative = e.tax_representative.as_ref().and_then(|t| t.vat_id.clone());
    let ids = [
        (&s.vat_id, "seller", Area::Seller),
        (&b.vat_id, "buyer", Area::Buyer),
        (&representative, "tax representative", Area::Seller),
    ];
    for (id, who, a) in ids {
        if let Some(v) = id {
            let prefix: String = v.trim().chars().take(2).collect();
            // Greece uses EL instead of its ISO code.
            c.need(
                prefix == "EL" || CODES.countries.contains(&prefix),
                a,
                "BR-CO-09",
                format!("The {who}’s VAT ID “{v}” does not start with a country code."),
                "Write the VAT ID with its country prefix, such as DE999000001.",
            );
        }
    }
    for (p, rule, who, a) in [
        (s, "BR-62", "seller", Area::Seller),
        (b, "BR-63", "buyer", Area::Buyer),
    ] {
        if let Some(x) = &p.endpoint {
            c.need(
                has(&x.scheme),
                a,
                rule,
                format!("The {who}’s electronic address does not say what kind of address it is."),
                "Choose the address type, for example e-mail (EM).",
            );
            if let Some(k) = &x.scheme {
                c.need(
                    CODES.eas.contains(k),
                    a,
                    "BR-CL-25",
                    format!("“{k}” is not a known type of electronic address."),
                    "Choose a type from the EAS list, such as EM, 0204 or 9930.",
                );
            }
        }
    }
    if let Some(d) = &e.delivery
        && let Some(a) = &d.address
    {
        c.need(
            has(&a.country),
            Area::Delivery,
            "BR-57",
            "The delivery address has no country.",
            "Choose the country of delivery.",
        );
        country(c, Area::Delivery, &a.country);
    }
}

fn allowance(c: &mut Check, a: &AllowanceCharge, line: Option<&str>) {
    let word = if a.charge { "surcharge" } else { "discount" };
    let area = if line.is_some() {
        Area::Lines
    } else {
        Area::Totals
    };
    let pick = |doc_a, doc_c, line_a, line_c| match (line.is_some(), a.charge) {
        (false, false) => doc_a,
        (false, true) => doc_c,
        (true, false) => line_a,
        (true, true) => line_c,
    };
    if !has(&a.amount) {
        c.add(
            Severity::Error,
            area,
            line,
            pick("BR-31", "BR-36", "BR-41", "BR-43"),
            format!("A {word} has no amount."),
            "Enter the amount or remove it.",
        );
    }
    if !has(&a.reason) && !has(&a.reason_code) {
        c.add(
            Severity::Error,
            area,
            line,
            pick("BR-33", "BR-38", "BR-42", "BR-44"),
            format!("A {word} has no reason."),
            "Say briefly what it is for.",
        );
    }
    if line.is_none() && !has(&a.category) {
        c.add(
            Severity::Error,
            area,
            line,
            pick("BR-32", "BR-37", "", ""),
            format!("A {word} does not say which VAT category it belongs to."),
            "Give it a VAT category.",
        );
    }
    if let Some(r) = &a.reason_code {
        let (set, rule) = if a.charge {
            (&CODES.charge_reasons, "BR-CL-20")
        } else {
            (&CODES.allowance_reasons, "BR-CL-19")
        };
        c.need(
            set.contains(r),
            area,
            rule,
            format!("“{r}” is not a known {word} reason code."),
            "Use a code from the list or give the reason in words.",
        );
    }
    if let Some(k) = &a.category {
        c.need(
            CODES.vat_categories.contains(k),
            area,
            "BR-CL-18",
            format!("“{k}” is not a VAT category."),
            "Use S, Z, E, AE, K, G or O.",
        );
    }
    c.number(
        &a.amount,
        area,
        &format!("A {word}"),
        Some(pick("BR-DEC-01", "BR-DEC-05", "BR-DEC-24", "BR-DEC-27")),
    );
    c.number(
        &a.base,
        area,
        &format!("The base of a {word}"),
        Some(pick("BR-DEC-02", "BR-DEC-06", "BR-DEC-25", "BR-DEC-28")),
    );
}

fn lines(c: &mut Check, e: &EInvoice) {
    c.need(
        !e.lines.is_empty(),
        Area::Lines,
        "BR-16",
        "The invoice has no lines.",
        "Add at least one line.",
    );
    for (i, l) in e.lines.iter().enumerate() {
        let n = l.id.clone().unwrap_or_else(|| (i + 1).to_string());
        let n = n.as_str();
        c.line(
            has(&l.id),
            n,
            "BR-21",
            format!("Line {n} has no line number."),
            "Number every line.",
        );
        c.line(
            has(&l.quantity),
            n,
            "BR-22",
            format!("Line {n} has no quantity."),
            "Enter a quantity.",
        );
        c.line(
            has(&l.unit),
            n,
            "BR-23",
            format!("Line {n} has no unit."),
            "Choose a unit such as hours or pieces.",
        );
        c.line(
            has(&l.net),
            n,
            "BR-24",
            format!("Line {n} has no amount."),
            "Enter quantity and price.",
        );
        c.line(
            has(&l.name),
            n,
            "BR-25",
            format!("Line {n} does not say what was sold."),
            "Name the item or service.",
        );
        c.line(
            has(&l.price),
            n,
            "BR-26",
            format!("Line {n} has no unit price."),
            "Enter the price.",
        );
        c.line(
            has(&l.category),
            n,
            "BR-CO-04",
            format!("Line {n} has no VAT category."),
            "Choose how VAT applies to the line.",
        );
        let price = c.number(
            &l.price,
            Area::Lines,
            &format!("The price on line {n}"),
            None,
        );
        let gross = c.number(
            &l.gross_price,
            Area::Lines,
            &format!("The gross price on line {n}"),
            None,
        );
        c.number(
            &l.quantity,
            Area::Lines,
            &format!("The quantity on line {n}"),
            None,
        );
        c.number(
            &l.net,
            Area::Lines,
            &format!("The amount on line {n}"),
            Some("BR-DEC-23"),
        );
        c.line(
            price.is_none_or(|p| p >= Decimal::ZERO),
            n,
            "BR-27",
            format!("Line {n} has a negative price."),
            "Keep the price positive and make the quantity negative instead.",
        );
        c.line(
            gross.is_none_or(|p| p >= Decimal::ZERO),
            n,
            "BR-28",
            format!("Line {n} has a negative gross price."),
            "Use a positive price.",
        );
        if let Some(u) = &l.unit {
            c.line(
                CODES.units.contains(u),
                n,
                "BR-CL-23",
                format!("Line {n} uses the unit “{u}”, which is not a known unit code."),
                "Choose a unit from the list.",
            );
        }
        if let Some(k) = &l.category {
            c.line(
                CODES.vat_categories.contains(k),
                n,
                "BR-CL-17",
                format!("Line {n} uses “{k}”, which is not a VAT category."),
                "Use S, Z, E, AE, K, G or O.",
            );
        }
        if let Some(s) = &l.standard_id {
            c.line(
                has(&s.scheme),
                n,
                "BR-64",
                format!("The product number on line {n} does not say what kind of number it is."),
                "Name the scheme, for example 0160 for GTIN.",
            );
        }
        if let Some(p) = &l.period {
            period(c, p, Some(n));
        }
        for a in &l.allowances {
            allowance(c, a, Some(n));
        }
    }
}

fn equal(
    c: &mut Check,
    rule: &str,
    what: &str,
    stated: Option<Decimal>,
    computed: Decimal,
    how: &str,
) {
    if let Some(s) = stated {
        c.need(
            s == money::round2(computed),
            Area::Totals,
            rule,
            format!("{what} is {}, but {how} gives {}.", show(s), show(computed)),
            "The sums must match to the cent. Ask the sender for a corrected invoice.",
        );
    }
}

fn totals(c: &mut Check, e: &EInvoice) {
    use Area::Totals as T;
    let t = e.totals.clone().unwrap_or_default();
    let fix = "The sender’s software must write this total.";
    c.need(
        has(&t.lines),
        T,
        "BR-12",
        "The sum of the lines is missing.",
        fix,
    );
    c.need(
        has(&t.net),
        T,
        "BR-13",
        "The total without VAT is missing.",
        fix,
    );
    c.need(
        has(&t.gross),
        T,
        "BR-14",
        "The total with VAT is missing.",
        fix,
    );
    c.need(has(&t.due), T, "BR-15", "The amount due is missing.", fix);
    let lines = c.number(&t.lines, T, "The sum of the lines", Some("BR-DEC-09"));
    let allow = c.number(&t.allowances, T, "The sum of discounts", Some("BR-DEC-10"));
    let charge = c.number(&t.charges, T, "The sum of surcharges", Some("BR-DEC-11"));
    let net = c.number(&t.net, T, "The total without VAT", Some("BR-DEC-12"));
    let tax = c.number(&t.tax, T, "The VAT total", Some("BR-DEC-13"));
    let gross = c.number(&t.gross, T, "The total with VAT", Some("BR-DEC-14"));
    c.number(
        &t.tax_accounting,
        T,
        "The VAT total in accounting currency",
        Some("BR-DEC-15"),
    );
    let prepaid = c.number(&t.prepaid, T, "The amount already paid", Some("BR-DEC-16"));
    let rounding = c.number(&t.rounding, T, "The rounding amount", Some("BR-DEC-17"));
    let due = c.number(&t.due, T, "The amount due", Some("BR-DEC-18"));

    let sum = |charge: bool| -> Decimal {
        e.allowances
            .iter()
            .filter(|a| a.charge == charge)
            .filter_map(|a| a.amount.as_deref().and_then(decimal))
            .sum()
    };
    for a in &e.allowances {
        allowance(c, a, None);
    }
    let line_sum: Decimal = e
        .lines
        .iter()
        .filter_map(|l| l.net.as_deref().and_then(decimal))
        .sum();
    equal(
        c,
        "BR-CO-10",
        "The sum of the lines",
        lines,
        line_sum,
        "adding up the lines",
    );
    let (a, h) = (sum(false), sum(true));
    if allow.is_some() || !a.is_zero() {
        equal(
            c,
            "BR-CO-11",
            "The sum of discounts",
            Some(or0(allow)),
            a,
            "adding up the discounts",
        );
    }
    if charge.is_some() || !h.is_zero() {
        equal(
            c,
            "BR-CO-12",
            "The sum of surcharges",
            Some(or0(charge)),
            h,
            "adding up the surcharges",
        );
    }
    if let Some(l) = lines {
        equal(
            c,
            "BR-CO-13",
            "The total without VAT",
            net,
            l - or0(allow) + or0(charge),
            "lines minus discounts plus surcharges",
        );
    }
    c.need(
        t.tax_count <= 1,
        T,
        "BR-CO-15",
        "The VAT total is stated more than once in the invoice currency.",
        "There must be a single VAT total.",
    );
    if let Some(n) = net {
        equal(
            c,
            "BR-CO-15",
            "The total with VAT",
            gross,
            n + or0(tax),
            "the total without VAT plus VAT",
        );
    }
    if let Some(g) = gross {
        equal(
            c,
            "BR-CO-16",
            "The amount due",
            due,
            g - or0(prepaid) + or0(rounding),
            "the total with VAT minus what was paid",
        );
    }
    if has(&e.tax_currency) && e.tax_currency != e.currency {
        c.need(
            has(&t.tax_accounting),
            T,
            "BR-53",
            "A VAT accounting currency is named, but the VAT in that currency is missing.",
            "Add the exchange rate so the VAT can be stated in that currency.",
        );
    }
    // On a credit note the money flows the other way, so nothing is due.
    let credit = e.credit_note_root || is(&e.type_code, "381");
    c.need(
        credit || due.is_none_or(|d| d <= Decimal::ZERO) || has(&e.due_date) || has(&e.terms),
        Area::Payment,
        "BR-CO-25",
        "Money is owed, but there is neither a due date nor payment terms.",
        "Set a due date.",
    );
}

struct Part {
    category: String,
    rate: Option<Decimal>,
    amount: Decimal,
    kind: u8, // 0 line, 1 discount, 2 surcharge
    line: Option<String>,
}

fn vat(c: &mut Check, e: &EInvoice) {
    use Area::Vat as V;
    let get = |v: &Txt| v.as_deref().and_then(decimal);
    c.need(
        !e.breakdown.is_empty(),
        V,
        "BR-CO-18",
        "The invoice has no VAT summary.",
        "Every invoice needs at least one VAT row, even when VAT is zero.",
    );
    for b in &e.breakdown {
        c.need(
            has(&b.taxable),
            V,
            "BR-45",
            "A VAT row has no taxable amount.",
            "Add the amount VAT is calculated on.",
        );
        c.need(
            has(&b.tax),
            V,
            "BR-46",
            "A VAT row has no VAT amount.",
            "Add the VAT amount, 0.00 if none.",
        );
        c.need(
            has(&b.category),
            V,
            "BR-47",
            "A VAT row has no category.",
            "Add the VAT category.",
        );
        c.need(
            has(&b.rate) || is(&b.category, "O"),
            V,
            "BR-48",
            "A VAT row has no rate.",
            "Add the VAT rate.",
        );
        if let Some(k) = &b.category {
            c.need(
                CODES.vat_categories.contains(k),
                V,
                "BR-CL-18",
                format!("“{k}” is not a VAT category."),
                "Use S, Z, E, AE, K, G or O.",
            );
        }
        if let Some(r) = &b.reason_code {
            c.need(
                CODES.vatex.contains(&r.to_uppercase()),
                V,
                "BR-CL-22",
                format!("“{r}” is not a known VAT exemption code."),
                "Remove the code and give the reason in words.",
            );
        }
        c.number(&b.taxable, V, "A taxable amount", Some("BR-DEC-19"));
        c.number(&b.tax, V, "A VAT amount", Some("BR-DEC-20"));
        if let (Some(n), Some(t)) = (get(&b.taxable), get(&b.tax)) {
            let expected = money::percent_of(n, or0(get(&b.rate)));
            // The official rule tolerates a difference of up to one currency unit.
            c.need(
                (t - expected).abs() < Decimal::ONE,
                V,
                "BR-CO-17",
                format!(
                    "VAT on {} at {} % should be {}, but the invoice says {}.",
                    show(n),
                    money::plain(or0(get(&b.rate))),
                    show(expected),
                    show(t)
                ),
                "Check the rate and recalculate.",
            );
        }
    }
    let tax_sum: Decimal = e.breakdown.iter().filter_map(|b| get(&b.tax)).sum();
    if let Some(t) = e.totals.as_ref().and_then(|t| get(&t.tax)) {
        c.need(
            t == tax_sum,
            V,
            "BR-CO-14",
            format!(
                "The VAT total is {}, but the VAT rows add up to {}.",
                show(t),
                show(tax_sum)
            ),
            "The total must equal the sum of the rows.",
        );
    }

    let mut parts: Vec<Part> = e
        .lines
        .iter()
        .map(|l| Part {
            category: l.category.clone().unwrap_or_default(),
            rate: get(&l.rate),
            amount: or0(get(&l.net)),
            kind: 0,
            line: l.id.clone(),
        })
        .collect();
    parts.extend(e.allowances.iter().map(|a| Part {
        category: a.category.clone().unwrap_or_default(),
        rate: get(&a.rate),
        amount: if a.charge {
            or0(get(&a.amount))
        } else {
            -or0(get(&a.amount))
        },
        kind: if a.charge { 2 } else { 1 },
        line: None,
    }));
    let blank = EParty::default();
    let (s, b) = (
        e.seller.as_ref().unwrap_or(&blank),
        e.buyer.as_ref().unwrap_or(&blank),
    );
    let rep_vat = e
        .tax_representative
        .as_ref()
        .is_some_and(|t| has(&t.vat_id));

    for k in ["S", "Z", "E", "AE", "K", "G", "O", "L", "M"] {
        let Some(prefix) = category_prefix(k) else {
            continue;
        };
        let name = category_name(k);
        let rule = |n: &str| format!("{prefix}-{n}");
        let used: Vec<&Part> = parts.iter().filter(|p| p.category == k).collect();
        let rows: Vec<&Breakdown> = e.breakdown.iter().filter(|b| is(&b.category, k)).collect();
        if used.is_empty() && rows.is_empty() {
            continue;
        }
        let taxed = matches!(k, "S" | "L" | "M");
        let row_ok = if taxed {
            !rows.is_empty()
        } else {
            rows.len() == 1
        };
        c.need(
            row_ok,
            V,
            &rule("01"),
            format!(
                "The invoice uses “{name}” but has {} VAT rows for it.",
                rows.len()
            ),
            if taxed {
                "Add a VAT row for each rate used."
            } else {
                "There must be exactly one VAT row for it."
            },
        );

        // -02, -03, -04: who has to be identified, for lines, discounts and surcharges.
        let seller_known = has(&s.vat_id) || rep_vat || (has(&s.tax_id) && !matches!(k, "K" | "G"));
        for (kind, n) in [(0u8, "02"), (1, "03"), (2, "04")] {
            if !used.iter().any(|p| p.kind == kind) {
                continue;
            }
            if k == "O" {
                c.need(!has(&s.vat_id) && !rep_vat && !has(&b.vat_id), V, &rule(n), "The invoice is outside the scope of VAT, but VAT IDs are given.", "Leave out the VAT IDs of both sides in the e-invoice, or choose another VAT treatment.");
                continue;
            }
            let need = if matches!(k, "K" | "G") {
                "VAT ID"
            } else {
                "VAT ID or tax number"
            };
            c.need(
                seller_known,
                Area::Seller,
                &rule(n),
                format!(
                    "The seller’s {need} is missing. Lines with VAT category “{name}” need it."
                ),
                "Add it to your business details in Settings.",
            );
            if k == "AE" {
                c.need(
                    has(&b.vat_id) || b.legal_id.is_some(),
                    Area::Buyer,
                    &rule(n),
                    "Reverse charge needs the buyer’s VAT ID or register number.",
                    "Add the client’s VAT ID.",
                );
            }
            if k == "K" {
                c.need(
                    has(&b.vat_id),
                    Area::Buyer,
                    &rule(n),
                    "An intra-EU supply needs the buyer’s VAT ID.",
                    "Add the client’s VAT ID.",
                );
            }
        }
        // -05, -06, -07: the rate.
        for p in &used {
            let n = ["05", "06", "07"][usize::from(p.kind.min(2))];
            let ok = match k {
                "S" => p.rate.is_some_and(|r| r > Decimal::ZERO),
                "L" | "M" => p.rate.is_some_and(|r| r >= Decimal::ZERO),
                "O" => p.rate.is_none(),
                _ => p.rate.is_some_and(|r| r.is_zero()),
            };
            if !ok {
                let want = match k {
                    "S" => "a rate above zero",
                    "L" | "M" => "a rate of zero or more",
                    "O" => "no rate at all",
                    _ => "a rate of 0 %",
                };
                let subject = match (&p.line, p.kind) {
                    (Some(l), _) => format!("Line {l}"),
                    (None, 0) => "A line".into(),
                    (None, 1) => "A discount".into(),
                    _ => "A surcharge".into(),
                };
                c.add(
                    Severity::Error,
                    if p.kind == 0 { Area::Lines } else { V },
                    p.line.as_deref(),
                    &rule(n),
                    format!("{subject} is {name} and must carry {want}."),
                    "Correct the VAT rate or the VAT treatment.",
                );
            }
        }
        // -08: taxable amount per category (and rate, where rates vary).
        for r in &rows {
            let rate = or0(get(&r.rate));
            let sum: Decimal = used
                .iter()
                .filter(|p| !taxed || or0(p.rate) == rate)
                .map(|p| p.amount)
                .sum();
            if let Some(n) = get(&r.taxable) {
                c.need(n == money::round2(sum), V, &rule("08"), format!("The VAT row “{name}”{} is based on {}, but the matching lines add up to {}.", if taxed { format!(" at {} %", money::plain(rate)) } else { String::new() }, show(n), show(sum)), "The taxable amount must equal the lines minus discounts plus surcharges.");
            }
            // -09: VAT amount.
            if !taxed && let Some(t) = get(&r.tax) {
                c.need(
                    t.is_zero(),
                    V,
                    &rule("09"),
                    format!("“{name}” must have no VAT, but the row says {}.", show(t)),
                    "Set the VAT to 0.00.",
                );
            }
            // -10: a reason exactly where there is an exemption.
            let reason = has(&r.reason) || has(&r.reason_code);
            if matches!(k, "S" | "Z" | "L" | "M") {
                c.need(
                    !reason,
                    V,
                    &rule("10"),
                    format!(
                        "The row “{name}” gives an exemption reason although nothing is exempt."
                    ),
                    "Remove the reason.",
                );
            } else {
                c.need(
                    reason,
                    V,
                    &rule("10"),
                    format!("The row “{name}” does not say why there is no VAT."),
                    "Add the reason for the exemption.",
                );
            }
        }
        if taxed {
            for p in &used {
                c.need(
                    rows.iter().any(|r| or0(get(&r.rate)) == or0(p.rate)),
                    V,
                    &rule("08"),
                    format!("There is no VAT row for {} %.", money::plain(or0(p.rate))),
                    "Add a VAT row for every rate used.",
                );
            }
        }
        if k == "K" {
            let d = e.delivery.clone().unwrap_or_default();
            c.need(
                has(&d.date)
                    || e.period
                        .as_ref()
                        .is_some_and(|p| has(&p.start) || has(&p.end)),
                Area::Delivery,
                "BR-IC-11",
                "An intra-EU supply needs the delivery date or billing period.",
                "Set the date of supply.",
            );
            c.need(
                d.address.as_ref().is_some_and(|a| has(&a.country)),
                Area::Delivery,
                "BR-IC-12",
                "An intra-EU supply needs the country the goods went to.",
                "Add the delivery country.",
            );
        }
        if k == "O" {
            c.need(
                e.breakdown.len() <= rows.len().max(1),
                V,
                "BR-O-11",
                "“Not subject to VAT” cannot be mixed with other VAT rows.",
                "Put the other items on a separate invoice.",
            );
            for (kind, n) in [(0u8, "BR-O-12"), (1, "BR-O-13"), (2, "BR-O-14")] {
                c.need(
                    !parts.iter().any(|p| p.kind == kind && p.category != "O"),
                    V,
                    n,
                    "“Not subject to VAT” cannot be mixed with other VAT categories.",
                    "Put the other items on a separate invoice.",
                );
            }
        }
    }
}

fn payment(c: &mut Check, e: &EInvoice) {
    use Area::Payment as P;
    for p in &e.payments {
        c.need(
            has(&p.code),
            P,
            "BR-49",
            "The way to pay is not named.",
            "Add a payment method.",
        );
        if let Some(k) = &p.code {
            c.need(
                CODES.payment_means.contains(k),
                P,
                "BR-CL-16",
                format!("“{k}” is not a known payment method."),
                "Use 58 for a SEPA transfer or 30 for other transfers.",
            );
            let transfer = matches!(k.as_str(), "30" | "58");
            c.need(
                !transfer || has(&p.iban),
                P,
                "BR-61",
                "Payment is by bank transfer, but there is no account number.",
                "Add your IBAN in Settings.",
            );
        }
        c.need(
            has(&p.iban) || !(has(&p.account_name) || has(&p.bic)),
            P,
            "BR-50",
            "Bank details are given without an account number.",
            "Add the IBAN.",
        );
        if let Some(card) = &p.card {
            c.warn(
                card.trim().chars().count() <= 10,
                P,
                "BR-51",
                "A full card number is printed.",
                "Show at most the first six and last four digits.",
            );
        }
    }
}

/// Peppol's tolerance: two cents, or half a unit for forints, which have no cents.
fn near(e: &EInvoice, a: Decimal, b: Decimal) -> bool {
    let slack = if is(&e.currency, "HUF") {
        Decimal::new(5, 1)
    } else {
        Decimal::new(2, 2)
    };
    (a - b).abs() <= slack
}

fn xrechnung(c: &mut Check, e: &EInvoice, spec: &str) {
    use Area::{Buyer, Delivery as Del, Document as D, Payment as P, Seller, Totals as T};
    let blank = EParty::default();
    let (s, b) = (
        e.seller.as_ref().unwrap_or(&blank),
        e.buyer.as_ref().unwrap_or(&blank),
    );
    c.need(
        !e.payments.is_empty(),
        P,
        "BR-DE-1",
        "XRechnung needs payment instructions.",
        "Add your bank account in Settings.",
    );
    c.need(
        has(&e.buyer_reference),
        Buyer,
        "BR-DE-15",
        "XRechnung needs the buyer’s reference.",
        "For public authorities this is the Leitweg-ID. Ask the client which reference to use.",
    );
    c.warn(
        spec.contains(":xrechnung_"),
        D,
        "BR-DE-21",
        "The file does not name XRechnung as its specification.",
        "Export it as XRechnung.",
    );
    match &s.contact {
        None => c.need(
            false,
            Seller,
            "BR-DE-2",
            "XRechnung needs a contact person at the seller.",
            "Add contact name, phone and e-mail in Settings.",
        ),
        Some(k) => {
            c.need(
                has(&k.name),
                Seller,
                "BR-DE-5",
                "The seller’s contact has no name.",
                "Add a contact name in Settings.",
            );
            c.need(
                has(&k.phone),
                Seller,
                "BR-DE-6",
                "The seller’s contact has no phone number.",
                "Add a phone number in Settings.",
            );
            c.need(
                has(&k.email),
                Seller,
                "BR-DE-7",
                "The seller’s contact has no e-mail address.",
                "Add an e-mail address in Settings.",
            );
            if let Some(p) = &k.phone {
                c.warn(
                    p.chars().filter(char::is_ascii_digit).count() >= 3,
                    Seller,
                    "BR-DE-27",
                    format!("“{p}” does not look like a phone number."),
                    "Use at least three digits.",
                );
            }
            if let Some(m) = &k.email {
                c.warn(
                    looks_like_email(m),
                    Seller,
                    "BR-DE-28",
                    format!("“{m}” does not look like an e-mail address."),
                    "Check the address.",
                );
            }
        }
    }
    let empty = EAddress::default();
    let sa = s.address.as_ref().unwrap_or(&empty);
    let ba = b.address.as_ref().unwrap_or(&empty);
    c.need(
        has(&sa.city),
        Seller,
        "BR-DE-3",
        "The seller’s city is missing.",
        "Add the city in Settings.",
    );
    c.need(
        has(&sa.postcode),
        Seller,
        "BR-DE-4",
        "The seller’s postcode is missing.",
        "Add the postcode in Settings.",
    );
    c.need(
        has(&ba.city),
        Buyer,
        "BR-DE-8",
        "The buyer’s city is missing.",
        "Add the client’s city.",
    );
    c.need(
        has(&ba.postcode),
        Buyer,
        "BR-DE-9",
        "The buyer’s postcode is missing.",
        "Add the client’s postcode.",
    );
    if let Some(a) = e.delivery.as_ref().and_then(|d| d.address.as_ref()) {
        c.need(
            has(&a.city),
            Del,
            "BR-DE-10",
            "The delivery address has no city.",
            "Add the city.",
        );
        c.need(
            has(&a.postcode),
            Del,
            "BR-DE-11",
            "The delivery address has no postcode.",
            "Add the postcode.",
        );
    }
    for r in &e.breakdown {
        c.need(
            has(&r.rate),
            Area::Vat,
            "BR-DE-14",
            "A VAT row has no rate.",
            "Add the rate, 0 if there is no VAT.",
        );
    }
    let taxed = e
        .lines
        .iter()
        .map(|l| &l.category)
        .chain(e.allowances.iter().map(|a| &a.category))
        .any(|k| k.as_deref().is_some_and(|k| k != "O"));
    c.need(
        !taxed || has(&s.vat_id) || has(&s.tax_id) || e.tax_representative.is_some(),
        Seller,
        "BR-DE-16",
        "The seller has neither a VAT ID nor a tax number.",
        "Add one of them in Settings.",
    );
    if let Some(t) = &e.type_code {
        c.warn(
            ["326", "380", "384", "389", "381", "875", "876", "877"].contains(&t.as_str()),
            D,
            "BR-DE-17",
            format!("XRechnung does not list document type {t}."),
            "Use 380 for an invoice or 381 for a credit note.",
        );
        c.warn(
            t != "384" || e.preceding.iter().any(|p| has(&p.number)),
            D,
            "BR-DE-26",
            "A corrected invoice should name the invoice it corrects.",
            "Add the earlier invoice number.",
        );
    }
    c.need(
        skonto_ok(e.terms.as_deref().unwrap_or("")),
        P,
        "BR-DE-18",
        "The early payment discount is not written the way XRechnung requires.",
        "Use a line such as #SKONTO#TAGE=14#PROZENT=2.00# followed by a line break.",
    );
    for p in &e.payments {
        let (transfer, card, debit) = (
            has(&p.iban),
            has(&p.card),
            has(&p.mandate) || has(&p.creditor_id) || has(&p.debited_iban),
        );
        c.need(
            !matches!(p.code.as_deref(), Some("49" | "59")) || has(&p.mandate),
            P,
            "PEPPOL-EN16931-R061",
            "Direct debit needs a mandate reference.",
            "Add the mandate reference.",
        );
        match p.code.as_deref() {
            Some(k @ ("30" | "58")) => {
                c.need(
                    transfer,
                    P,
                    "BR-DE-23-a",
                    "Bank transfer is chosen, but the account is missing.",
                    "Add your IBAN in Settings.",
                );
                c.need(
                    !card && !debit,
                    P,
                    "BR-DE-23-b",
                    "Bank transfer is mixed with card or direct debit details.",
                    "Keep one way to pay.",
                );
                c.warn(
                    k != "58" || p.iban.as_deref().is_some_and(iban::is_valid),
                    P,
                    "BR-DE-19",
                    "The IBAN is not valid.",
                    "Check the IBAN for a typing mistake.",
                );
            }
            Some("48" | "54" | "55") => {
                c.need(
                    card,
                    P,
                    "BR-DE-24-a",
                    "Card payment is chosen, but the card details are missing.",
                    "Add the last digits of the card.",
                );
                c.need(
                    !transfer && !debit,
                    P,
                    "BR-DE-24-b",
                    "Card payment is mixed with other payment details.",
                    "Keep one way to pay.",
                );
            }
            Some("59") => {
                c.need(
                    debit,
                    P,
                    "BR-DE-25-a",
                    "Direct debit is chosen, but its details are missing.",
                    "Add mandate, creditor ID and account.",
                );
                c.need(
                    !transfer && !card && !has(&p.bic),
                    P,
                    "BR-DE-25-b",
                    "Direct debit is mixed with other payment details.",
                    "Keep one way to pay.",
                );
                c.warn(
                    p.debited_iban.as_deref().is_some_and(iban::is_valid),
                    P,
                    "BR-DE-20",
                    "The debited IBAN is not valid.",
                    "Check the IBAN.",
                );
            }
            _ => {}
        }
        if debit {
            c.need(
                has(&p.creditor_id),
                P,
                "BR-DE-30",
                "Direct debit needs the creditor identifier.",
                "Add the creditor identifier.",
            );
            c.need(
                has(&p.debited_iban),
                P,
                "BR-DE-31",
                "Direct debit needs the account to be debited.",
                "Add the buyer’s IBAN.",
            );
        }
    }
    let supplied = e.delivery.as_ref().is_some_and(|d| has(&d.date))
        || e.period.is_some()
        || (!e.lines.is_empty() && e.lines.iter().all(|l| l.period.is_some()));
    if !supplied {
        c.add(
            Severity::Info,
            Del,
            None,
            "BR-DE-TMP-32",
            "The invoice does not say when the work was done or the goods delivered.".into(),
            "Add a date of supply or a billing period.",
        );
    }

    c.need(
        e.business_process
            .as_deref()
            .is_some_and(|p| p.starts_with("urn:fdc:peppol.eu:")),
        D,
        "PEPPOL-EN16931-R001",
        "The business process identifier is missing.",
        "The sender’s software must fill BT-23.",
    );
    c.need(
        !has(&e.tax_currency) || e.tax_currency != e.currency,
        D,
        "PEPPOL-EN16931-R005",
        "The VAT accounting currency repeats the invoice currency.",
        "Name it only when it differs.",
    );
    c.need(
        b.endpoint.is_some(),
        Buyer,
        "PEPPOL-EN16931-R010",
        "XRechnung needs the buyer’s electronic address.",
        "Add the client’s e-mail or Peppol address.",
    );
    c.need(
        s.endpoint.is_some(),
        Seller,
        "PEPPOL-EN16931-R020",
        "XRechnung needs the seller’s electronic address.",
        "Add your e-mail or Peppol address in Settings.",
    );
    let mut names: Vec<&str> = e
        .attachments
        .iter()
        .filter_map(|a| a.filename.as_deref())
        .collect();
    names.sort_unstable();
    c.need(
        names.windows(2).all(|w| w[0] != w[1]),
        D,
        "BR-DE-22",
        "Two attached files have the same name.",
        "Rename one of the files.",
    );
    for u in e.attachments.iter().filter_map(|a| a.url.as_deref()) {
        let absolute = u.split_once(':').is_some_and(|(s, _)| {
            s.len() >= 2
                && s.starts_with(|c: char| c.is_ascii_alphabetic())
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
        });
        c.need(
            absolute,
            D,
            "BR-TMP-2",
            format!("The link “{u}” to a supporting document is incomplete."),
            "Use a full address starting with https://.",
        );
    }
    let get = |v: &Txt| v.as_deref().and_then(decimal);
    let on_lines = e
        .lines
        .iter()
        .flat_map(|l| l.allowances.iter().map(move |a| (l.id.as_deref(), a)));
    for (line, a) in e.allowances.iter().map(|a| (None, a)).chain(on_lines) {
        let area = if line.is_some() { Area::Lines } else { T };
        match (get(&a.base), get(&a.percent), or0(get(&a.amount))) {
            (Some(base), Some(p), v) if !near(e, base * p / Decimal::ONE_HUNDRED, v) => {
                c.add(
                    Severity::Error,
                    area,
                    line,
                    "PEPPOL-EN16931-R040",
                    format!(
                        "A discount or surcharge of {} % on {} is not {}.",
                        money::plain(p),
                        show(base),
                        show(v)
                    ),
                    "Recalculate the discount.",
                );
            }
            (None, Some(_), _) => c.add(
                Severity::Error,
                area,
                line,
                "PEPPOL-EN16931-R041",
                "A percentage discount or surcharge does not say what it is a percentage of."
                    .into(),
                "Add the base amount.",
            ),
            (Some(_), None, _) => c.add(
                Severity::Error,
                area,
                line,
                "PEPPOL-EN16931-R042",
                "A discount or surcharge has a base amount but no percentage.".into(),
                "Add the percentage or remove the base.",
            ),
            _ => {}
        }
    }
    if let Some(t) = &e.totals
        && let (Some(x), Some(y)) = (get(&t.tax), get(&t.tax_accounting))
    {
        c.need(
            x.is_zero() || y.is_zero() || (x > Decimal::ZERO) == (y > Decimal::ZERO),
            T,
            "PEPPOL-EN16931-R055",
            "VAT is positive in one currency and negative in the other.",
            "Check the exchange rate.",
        );
    }
    for l in &e.lines {
        let n = l.id.as_deref().unwrap_or("?");
        let base = get(&l.base_quantity);
        c.line(
            base.is_none_or(|q| q > Decimal::ZERO),
            n,
            "PEPPOL-EN16931-R121",
            format!("Line {n} prices per zero or negative units."),
            "Use a positive base quantity.",
        );
        c.line(
            l.base_unit.is_none() || l.base_unit == l.unit,
            n,
            "PEPPOL-EN16931-R130",
            format!("Line {n} prices in one unit and counts in another."),
            "Use the same unit for both.",
        );
        if let (Some(g), Some(p)) = (get(&l.gross_price), get(&l.price)) {
            c.line(
                p == g - or0(get(&l.price_discount)),
                n,
                "PEPPOL-EN16931-R046",
                format!("On line {n} the net price is not the gross price minus the discount."),
                "Correct the prices.",
            );
        }
        if let (Some(q), Some(p), Some(net)) = (get(&l.quantity), get(&l.price), get(&l.net)) {
            let per = base.filter(|b| !b.is_zero()).unwrap_or(Decimal::ONE);
            let extra: Decimal = l
                .allowances
                .iter()
                .filter_map(|a| get(&a.amount).map(|v| if a.charge { v } else { -v }))
                .sum();
            let want = q.checked_mul(p / per).map(|v| v + extra);
            c.line(
                want.is_some_and(|w| near(e, w, net)),
                n,
                "PEPPOL-EN16931-R120",
                format!(
                    "Line {n} says {}, but quantity times price gives {}.",
                    show(net),
                    want.map_or("a number out of range".into(), show)
                ),
                "Recalculate the line.",
            );
        }
        if let (Some(lp), Some(hp)) = (&l.period, &e.period) {
            let early = matches!((&lp.start, &hp.start), (Some(a), Some(b)) if a < b);
            let late = matches!((&lp.end, &hp.end), (Some(a), Some(b)) if a > b);
            c.line(
                !early,
                n,
                "PEPPOL-EN16931-R110",
                format!("Line {n} starts before the invoice period."),
                "Adjust the dates.",
            );
            c.line(
                !late,
                n,
                "PEPPOL-EN16931-R111",
                format!("Line {n} ends after the invoice period."),
                "Adjust the dates.",
            );
        }
    }
}

fn looks_like_email(s: &str) -> bool {
    let s = s.trim();
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !s.contains(char::is_whitespace)
        && !domain.contains('@')
        && domain.contains('.')
        && domain.split('.').all(|p| !p.is_empty())
}

/// BR-DE-18. Lines starting with `#` must follow the Skonto grammar and the text must
/// end with a line break after the last of them.
fn skonto_ok(terms: &str) -> bool {
    let lines: Vec<&str> = terms
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    let mut last = None;
    for (i, l) in lines.iter().enumerate() {
        let l = l.trim();
        if !l.starts_with('#') {
            continue;
        }
        last = Some(i);
        let Some(body) = l
            .strip_prefix("#SKONTO#TAGE=")
            .and_then(|b| b.strip_suffix('#'))
        else {
            return false;
        };
        let mut seg = body.split('#');
        let days = seg
            .next()
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
        let two = |s: &str| {
            s.split_once('.').is_some_and(|(i, f)| {
                !i.is_empty()
                    && f.len() == 2
                    && (i.to_owned() + f).bytes().all(|b| b.is_ascii_digit())
            })
        };
        let percent = seg
            .next()
            .and_then(|p| p.strip_prefix("PROZENT="))
            .is_some_and(two);
        let base = seg.next().is_none_or(|b| {
            b.strip_prefix("BASISBETRAG=")
                .is_some_and(|v| two(v.strip_prefix('-').unwrap_or(v)))
        });
        if !days || !percent || !base || seg.next().is_some() {
            return false;
        }
    }
    last.is_none_or(|i| i + 1 < lines.len())
}

#[cfg(test)]
mod unit {
    use super::*;
    #[test]
    fn skonto_grammar() {
        assert!(skonto_ok(""));
        assert!(skonto_ok("Payable within 14 days"));
        assert!(skonto_ok("Text\n#SKONTO#TAGE=14#PROZENT=2.00#\n"));
        assert!(skonto_ok(
            "#SKONTO#TAGE=7#PROZENT=3.00#BASISBETRAG=-10.00#\n"
        ));
        for bad in [
            "#SKONTO#TAGE=14#PROZENT=2.00#",
            "#SKONTO#TAGE=14#PROZENT=2#\n",
            "#skonto#TAGE=14#PROZENT=2.00#\n",
            "#SKONTO#TAGE=x#PROZENT=2.00#\n",
        ] {
            assert!(!skonto_ok(bad), "{bad}");
        }
    }
    #[test]
    fn emails() {
        assert!(looks_like_email("a@b.example"));
        for bad in ["a", "a@b", "a@@b.de", "a b@c.example", "a@.de"] {
            assert!(!looks_like_email(bad), "{bad}");
        }
    }
}
