// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::rules::{self, Severity, validate};
use super::*;
use crate::core::doc::{self, tests::d, tests::line, *};

pub fn sample() -> Document {
    let mut s = Document {
        number: "RE-2026-0042".into(),
        issue_date: "2026-11-03".into(),
        due_date: "2026-11-17".into(),
        delivery_date: "2026-10-30".into(),
        language: Lang::De,
        buyer_reference: "04011000-12345-34".into(),
        order_reference: "PO-88".into(),
        intro: "Vielen Dank für Ihren Auftrag & <Grüße>.".into(),
        payment_terms: "Zahlbar innerhalb von 14 Tagen.".into(),
        skonto_days: 7,
        skonto_percent: d("2"),
        ..Document::default()
    };
    s.seller = Party {
        name: "Atelier Morgenrot".into(),
        address: Address {
            line1: "Lindenhof 4".into(),
            postcode: "50667".into(),
            city: "Köln".into(),
            country: "DE".into(),
            ..Address::default()
        },
        vat_id: "DE999000001".into(),
        tax_number: "214/5678/0001".into(),
        contact_name: "Mira Holt".into(),
        phone: "+49 221 000000".into(),
        email: "rechnung@morgenrot.example".into(),
        ..Party::default()
    };
    s.bank = Bank {
        account_name: "Atelier Morgenrot".into(),
        iban: "DE89370400440532013000".into(),
        bic: "BEISDEFFXXX".into(),
        bank_name: String::new(),
    };
    s.buyer = Party {
        name: "Stadtwerke Beispielstadt".into(),
        address: Address {
            line1: "Am Markt 1".into(),
            line2: "Gebäude C".into(),
            postcode: "12345".into(),
            city: "Beispielstadt".into(),
            country: "DE".into(),
            ..Address::default()
        },
        vat_id: "DE999000006".into(),
        email: "eingang@beispielstadt.example".into(),
        ..Party::default()
    };
    let mut l = line("12.5", "95", "19");
    l.unit = "HUR".into();
    l.discount_percent = d("10");
    l.description = "Entwurf und Reinzeichnung".into();
    s.lines = vec![l, line("3", "24.90", "7")];
    s.discount_percent = d("2.5");
    s
}

fn write(e: &EInvoice) -> String {
    match e.syntax {
        Syntax::Cii => cii::write(e),
        Syntax::Ubl => ubl::write(e),
    }
}

/// All combinations the app can produce.
fn variants() -> Vec<(String, Document)> {
    let mut out = vec![("domestic".to_string(), sample())];
    let mut credit = sample();
    credit.kind = DocKind::CreditNote;
    credit.preceding = vec![Reference {
        document_id: "x".into(),
        number: "RE-1".into(),
        date: "2026-10-01".into(),
    }];
    out.push(("credit".into(), credit));
    let mut dep = sample();
    dep.kind = DocKind::Deposit;
    out.push(("deposit".into(), dep));
    let mut fin = sample();
    fin.lines.push(line("-1", "200", "19"));
    fin.discount_percent = d("0");
    out.push(("final with deduction".into(), fin));
    let mut fixed = sample();
    fixed.discount_percent = d("0");
    fixed.discount_amount = d("33.33");
    out.push(("fixed discount".into(), fixed));
    let mut mixed = sample();
    mixed.lines[1].vat_exempt = true;
    out.push(("mixed exempt".into(), mixed));
    let mut zero = sample();
    zero.lines[1].vat_rate = d("0");
    out.push(("zero rated".into(), zero));
    for t in [
        Treatment::SmallBusiness,
        Treatment::ReverseCharge,
        Treatment::IntraEu,
        Treatment::Export,
        Treatment::Exempt,
        Treatment::OutsideScope,
    ] {
        let mut x = sample();
        x.treatment = t;
        out.push((format!("{t:?}"), x));
    }
    let mut small = sample();
    small.treatment = Treatment::SmallBusiness;
    small.seller.vat_id.clear();
    out.push(("small business with tax number only".into(), small));
    let mut fx = sample();
    fx.currency = "CHF".into();
    fx.fx_rate = d("1.0637");
    out.push(("foreign currency".into(), fx));
    let mut period = sample();
    period.delivery_date.clear();
    period.period_start = "2026-10-01".into();
    period.period_end = "2026-10-31".into();
    out.push(("period".into(), period));
    let mut fr = sample();
    fr.treatment = Treatment::SmallBusiness;
    fr.language = Lang::Fr;
    fr.seller.address.country = "FR".into();
    fr.seller.registration_id = "123456789".into();
    out.push(("franchise en base".into(), fr));
    out
}

#[test]
fn everything_we_write_passes_the_rules_after_reading_it_back() {
    // Kept so scripts/validate-official.sh can run the official validators over them.
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/out/xml");
    std::fs::create_dir_all(&out).unwrap();
    for (name, d) in variants() {
        for profile in [Profile::En16931, Profile::Xrechnung] {
            for syntax in [Syntax::Cii, Syntax::Ubl] {
                let e = from_document(&d, profile, syntax);
                let xml = write(&e);
                let file = format!("{}-{profile:?}-{syntax:?}.xml", name.replace(' ', "-"));
                std::fs::write(out.join(file), &xml).unwrap();
                let back = read::parse(&xml).unwrap();
                let r = validate(&back, false);
                assert_eq!(r.xrechnung, profile == Profile::Xrechnung);
                assert!(
                    r.findings.is_empty(),
                    "{name} {profile:?} {syntax:?}: {:#?}\n{xml}",
                    r.findings
                );
            }
        }
    }
}

#[test]
fn reading_returns_what_was_written() {
    for (name, d) in variants() {
        for syntax in [Syntax::Cii, Syntax::Ubl] {
            let mut e = from_document(&d, Profile::Xrechnung, syntax);
            let back = read::parse(&write(&e)).unwrap();
            if syntax == Syntax::Ubl && e.notes.len() > 1 {
                let text = e
                    .notes
                    .iter()
                    .map(|n| n.text.clone())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                e.notes = vec![Note {
                    subject: None,
                    text,
                }];
            }
            assert_eq!(back, e, "{name} {syntax:?}");
        }
    }
}

#[test]
fn both_syntaxes_state_the_same_amounts() {
    for (_, d) in variants() {
        let a = read::parse(&write(&from_document(&d, Profile::En16931, Syntax::Cii))).unwrap();
        let b = read::parse(&write(&from_document(&d, Profile::En16931, Syntax::Ubl))).unwrap();
        assert_eq!(a.totals, b.totals);
        assert_eq!(a.breakdown, b.breakdown);
        assert_eq!(a.lines, b.lines);
    }
}

#[test]
fn exact_cii_fragments() {
    let xml = write(&from_document(&sample(), Profile::Xrechnung, Syntax::Cii));
    for s in [
        "<ram:ID>urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0</ram:ID>",
        "<udt:DateTimeString format=\"102\">20261103</udt:DateTimeString>",
        "<ram:BilledQuantity unitCode=\"HUR\">12.5</ram:BilledQuantity>",
        "Auftrag &amp; &lt;Grüße&gt;.",
        "#SKONTO#TAGE=7#PROZENT=2.00#\n",
        "<ram:TaxTotalAmount currencyID=\"EUR\">",
    ] {
        assert!(xml.contains(s), "{s}\n{xml}");
    }
    // 12.5 × 95 = 1187.50, minus 10 % = 1068.75; 3 × 24.90 = 74.70. Minus 2.5 %.
    let t = doc::totals(&sample());
    assert_eq!((t.line_total, t.discount), (d("1143.45"), d("28.59")));
    assert_eq!(
        (t.net, t.tax, t.gross),
        (d("1114.86"), d("203.09"), d("1317.95"))
    );
}

fn broken(f: impl FnOnce(&mut EInvoice)) -> Vec<String> {
    let mut e = from_document(&sample(), Profile::Xrechnung, Syntax::Ubl);
    f(&mut e);
    validate(&e, false)
        .findings
        .into_iter()
        .map(|f| f.rule)
        .collect()
}

macro_rules! breaks {
    ($rule:literal, |$e:ident| $body:expr) => {
        let got = broken(|$e| {
            $body;
        });
        assert!(
            got.iter().any(|r| r == $rule),
            "{} not raised, got {:?}",
            $rule,
            got
        );
    };
}

#[test]
fn each_broken_field_raises_its_rule() {
    breaks!("BR-01", |e| e.specification_id = None);
    breaks!("BR-02", |e| e.number = None);
    breaks!("BR-03", |e| e.issue_date = None);
    breaks!("BR-04", |e| e.type_code = None);
    breaks!("BR-05", |e| e.currency = None);
    breaks!("BR-06", |e| e.seller.as_mut().unwrap().name = None);
    breaks!("BR-07", |e| e.buyer.as_mut().unwrap().name = None);
    breaks!("BR-08", |e| e.seller.as_mut().unwrap().address = None);
    breaks!("BR-09", |e| e
        .seller
        .as_mut()
        .unwrap()
        .address
        .as_mut()
        .unwrap()
        .country = None);
    breaks!("BR-10", |e| e.buyer.as_mut().unwrap().address = None);
    breaks!("BR-11", |e| e
        .buyer
        .as_mut()
        .unwrap()
        .address
        .as_mut()
        .unwrap()
        .country = None);
    breaks!("BR-12", |e| e.totals.as_mut().unwrap().lines = None);
    breaks!("BR-13", |e| e.totals.as_mut().unwrap().net = None);
    breaks!("BR-14", |e| e.totals.as_mut().unwrap().gross = None);
    breaks!("BR-15", |e| e.totals.as_mut().unwrap().due = None);
    breaks!("BR-16", |e| e.lines.clear());
    breaks!("BR-21", |e| e.lines[0].id = None);
    breaks!("BR-22", |e| e.lines[0].quantity = None);
    breaks!("BR-23", |e| e.lines[0].unit = None);
    breaks!("BR-24", |e| e.lines[0].net = None);
    breaks!("BR-25", |e| e.lines[0].name = None);
    breaks!("BR-26", |e| e.lines[0].price = None);
    breaks!("BR-27", |e| e.lines[0].price = Some("-1".into()));
    breaks!("BR-28", |e| e.lines[0].gross_price = Some("-1".into()));
    breaks!("BR-29", |e| e.period = Some(Period {
        start: Some("2026-02-01".into()),
        end: Some("2026-01-01".into())
    }));
    breaks!("BR-30", |e| e.lines[0].period = Some(Period {
        start: Some("2026-02-01".into()),
        end: Some("2026-01-01".into())
    }));
    breaks!("BR-31", |e| e.allowances[0].amount = None);
    breaks!("BR-32", |e| e.allowances[0].category = None);
    breaks!("BR-33", |e| {
        e.allowances[0].reason = None;
        e.allowances[0].reason_code = None
    });
    breaks!("BR-41", |e| e.lines[0].allowances[0].amount = None);
    breaks!("BR-45", |e| e.breakdown[0].taxable = None);
    breaks!("BR-46", |e| e.breakdown[0].tax = None);
    breaks!("BR-47", |e| e.breakdown[0].category = None);
    breaks!("BR-48", |e| e.breakdown[0].rate = None);
    breaks!("BR-49", |e| e.payments[0].code = None);
    breaks!("BR-61", |e| e.payments[0].iban = None);
    breaks!("BR-53", |e| e.tax_currency = Some("CHF".into()));
    breaks!("BR-55", |e| e.preceding.push(Preceding::default()));
    breaks!("BR-62", |e| e
        .seller
        .as_mut()
        .unwrap()
        .endpoint
        .as_mut()
        .unwrap()
        .scheme = None);
    breaks!("BR-63", |e| e
        .buyer
        .as_mut()
        .unwrap()
        .endpoint
        .as_mut()
        .unwrap()
        .scheme = None);
    breaks!("BR-CO-04", |e| e.lines[0].category = None);
    breaks!("BR-CO-09", |e| e.seller.as_mut().unwrap().vat_id =
        Some("123".into()));
    breaks!("BR-CO-10", |e| e.totals.as_mut().unwrap().lines =
        Some("1.00".into()));
    breaks!("BR-CO-11", |e| e.totals.as_mut().unwrap().allowances = None);
    breaks!("BR-CO-12", |e| e.totals.as_mut().unwrap().charges =
        Some("5.00".into()));
    breaks!("BR-CO-13", |e| e.totals.as_mut().unwrap().net =
        Some("1114.87".into()));
    breaks!("BR-CO-14", |e| e.totals.as_mut().unwrap().tax =
        Some("203.08".into()));
    breaks!("BR-CO-15", |e| e.totals.as_mut().unwrap().gross =
        Some("1317.94".into()));
    breaks!("BR-CO-16", |e| e.totals.as_mut().unwrap().due =
        Some("0.00".into()));
    breaks!("BR-CO-17", |e| e.breakdown[0].tax = Some("1.00".into()));
    breaks!("BR-CO-18", |e| e.breakdown.clear());
    breaks!("BR-CO-19", |e| e.period = Some(Period::default()));
    breaks!("BR-CO-25", |e| {
        e.due_date = None;
        e.terms = None
    });
    breaks!("BR-CO-26", |e| {
        let s = e.seller.as_mut().unwrap();
        s.vat_id = None;
        s.legal_id = None;
        s.ids.clear()
    });
    breaks!("BR-DEC-14", |e| e.totals.as_mut().unwrap().gross =
        Some("1317.950".into()));
    breaks!("BR-DEC-23", |e| e.lines[0].net = Some("1068.7500".into()));
    breaks!("BR-CL-01", |e| e.type_code = Some("999".into()));
    breaks!("BR-CL-04", |e| e.currency = Some("EURO".into()));
    breaks!("BR-CL-14", |e| e
        .buyer
        .as_mut()
        .unwrap()
        .address
        .as_mut()
        .unwrap()
        .country = Some("GERMANY".into()));
    breaks!("BR-CL-16", |e| e.payments[0].code = Some("999".into()));
    breaks!("BR-CL-17", |e| e.lines[0].category = Some("X".into()));
    breaks!("BR-CL-19", |e| e.allowances[0].reason_code =
        Some("ZZ".into()));
    breaks!("BR-CL-23", |e| e.lines[0].unit = Some("hours".into()));
    breaks!("BR-CL-25", |e| e
        .buyer
        .as_mut()
        .unwrap()
        .endpoint
        .as_mut()
        .unwrap()
        .scheme = Some("9999".into()));
    breaks!("BR-S-02", |e| {
        let s = e.seller.as_mut().unwrap();
        s.vat_id = None;
        s.tax_id = None
    });
    breaks!("BR-S-05", |e| e.lines[0].rate = Some("0".into()));
    breaks!("BR-S-06", |e| e.allowances[0].rate = Some("0".into()));
    breaks!("BR-S-08", |e| e.breakdown[0].taxable = Some("1.00".into()));
    breaks!("BR-S-10", |e| e.breakdown[0].reason =
        Some("because".into()));
    breaks!("BR-DE-1", |e| e.payments.clear());
    breaks!("BR-DE-2", |e| e.seller.as_mut().unwrap().contact = None);
    breaks!("BR-DE-3", |e| e
        .seller
        .as_mut()
        .unwrap()
        .address
        .as_mut()
        .unwrap()
        .city = None);
    breaks!("BR-DE-5", |e| e
        .seller
        .as_mut()
        .unwrap()
        .contact
        .as_mut()
        .unwrap()
        .name = None);
    breaks!("BR-DE-6", |e| e
        .seller
        .as_mut()
        .unwrap()
        .contact
        .as_mut()
        .unwrap()
        .phone = None);
    breaks!("BR-DE-7", |e| e
        .seller
        .as_mut()
        .unwrap()
        .contact
        .as_mut()
        .unwrap()
        .email = None);
    breaks!("BR-DE-9", |e| e
        .buyer
        .as_mut()
        .unwrap()
        .address
        .as_mut()
        .unwrap()
        .postcode = None);
    breaks!("BR-DE-15", |e| e.buyer_reference = None);
    breaks!("BR-DE-17", |e| e.type_code = Some("386".into()));
    breaks!("BR-DE-18", |e| e.terms =
        Some("#SKONTO#TAGE=7#PROZENT=2#\n".into()));
    breaks!("BR-DE-19", |e| e.payments[0].iban =
        Some("DE00370400440532013000".into()));
    breaks!("BR-DE-TMP-32", |e| e.delivery = None);
    breaks!("PEPPOL-EN16931-R001", |e| e.business_process = None);
    breaks!("PEPPOL-EN16931-R010", |e| e
        .buyer
        .as_mut()
        .unwrap()
        .endpoint = None);
    breaks!("PEPPOL-EN16931-R020", |e| e
        .seller
        .as_mut()
        .unwrap()
        .endpoint = None);
    breaks!("PEPPOL-EN16931-R040", |e| e.allowances[0].amount =
        Some("99.00".into()));
    breaks!("PEPPOL-EN16931-R041", |e| e.allowances[0].base = None);
    breaks!("PEPPOL-EN16931-R042", |e| e.allowances[0].percent = None);
    breaks!("PEPPOL-EN16931-R120", |e| e.lines[1].quantity =
        Some("4".into()));
}

fn treated(t: Treatment, f: impl FnOnce(&mut EInvoice)) -> Vec<String> {
    let mut s = sample();
    s.treatment = t;
    let mut e = from_document(&s, Profile::En16931, Syntax::Cii);
    f(&mut e);
    validate(&e, false)
        .findings
        .into_iter()
        .map(|f| f.rule)
        .collect()
}

#[test]
fn special_vat_rules() {
    let no_buyer_vat = |e: &mut EInvoice| e.buyer.as_mut().unwrap().vat_id = None;
    let no_reason = |e: &mut EInvoice| {
        e.breakdown[0].reason = None;
        e.breakdown[0].reason_code = None;
    };
    let has = |v: Vec<String>, r: &str| assert!(v.iter().any(|x| x == r), "{r}: {v:?}");
    has(treated(Treatment::ReverseCharge, no_buyer_vat), "BR-AE-02");
    has(treated(Treatment::ReverseCharge, no_reason), "BR-AE-10");
    has(
        treated(Treatment::ReverseCharge, |e| {
            e.lines[0].rate = Some("19".into())
        }),
        "BR-AE-05",
    );
    has(
        treated(Treatment::ReverseCharge, |e| {
            e.breakdown[0].tax = Some("0.50".into())
        }),
        "BR-AE-09",
    );
    has(treated(Treatment::IntraEu, no_buyer_vat), "BR-IC-02");
    has(
        treated(Treatment::IntraEu, |e| e.delivery = None),
        "BR-IC-11",
    );
    has(
        treated(Treatment::IntraEu, |e| e.delivery = None),
        "BR-IC-12",
    );
    has(
        treated(Treatment::Export, |e| {
            e.seller.as_mut().unwrap().vat_id = None
        }),
        "BR-G-02",
    );
    has(treated(Treatment::SmallBusiness, no_reason), "BR-E-10");
    has(
        treated(Treatment::Exempt, |e| e.breakdown.clear()),
        "BR-E-01",
    );
    has(
        treated(Treatment::OutsideScope, |e| {
            e.seller.as_mut().unwrap().vat_id = Some("DE999000001".into())
        }),
        "BR-O-02",
    );
    has(
        treated(Treatment::OutsideScope, |e| {
            e.lines[0].rate = Some("0".into())
        }),
        "BR-O-05",
    );
    has(
        treated(Treatment::OutsideScope, |e| {
            e.breakdown.push(Breakdown {
                category: Some("S".into()),
                ..Breakdown::default()
            })
        }),
        "BR-O-11",
    );
}

#[test]
fn hostile_and_foreign_files_are_refused_politely() {
    let xxe = "<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY a SYSTEM \"file:///c:/windows/win.ini\">]><Invoice>&a;</Invoice>";
    assert!(read::parse(xxe).is_err());
    assert!(
        read::parse("not xml")
            .unwrap_err()
            .contains("not well-formed")
    );
    assert!(read::parse("<html/>").unwrap_err().contains("html"));
    let z1 =
        "<rsm:CrossIndustryDocument xmlns:rsm=\"urn:ferd:CrossIndustryDocument:invoice:1p0\"/>";
    assert!(read::parse(z1).unwrap_err().contains("ZUGFeRD 1.0"));
    let empty = "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"/>";
    let r = validate(&read::parse(empty).unwrap(), false);
    assert!(r.errors > 10);
}

#[test]
fn malformed_numbers_are_named_not_fatal() {
    let mut e = from_document(&sample(), Profile::En16931, Syntax::Cii);
    e.totals.as_mut().unwrap().gross = Some("1.317,94".into());
    e.lines[0].quantity = Some("9".repeat(60));
    let r = validate(&e, false);
    assert!(
        r.findings
            .iter()
            .any(|f| f.rule == "FORMAT" && f.problem.contains("1.317,94"))
    );
}

#[test]
fn every_reported_rule_is_a_listed_rule() {
    let mut e = from_document(&sample(), Profile::Xrechnung, Syntax::Ubl);
    e.seller = None;
    e.buyer = None;
    e.totals = None;
    e.breakdown.clear();
    e.payments.clear();
    for f in validate(&e, true).findings {
        let known = f.rule == "FORMAT"
            || rules::CORE_RULES.contains(&f.rule.as_str())
            || rules::XR_RULES.contains(&f.rule.as_str())
            || rules::EXTRA_CATEGORY_RULES.contains(&f.rule.as_str())
            || rules::CATEGORY_RULES
                .iter()
                .any(|n| f.rule.ends_with(&format!("-{n}")));
        assert!(known, "{}", f.rule);
        assert!(!f.problem.is_empty() && !f.fix.is_empty());
        assert!(f.severity <= Severity::Info);
    }
}
