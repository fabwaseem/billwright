// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Turn a Billwright document into the EN 16931 semantic model.

use super::model::*;
use crate::core::doc::{self, DocKind, Document, Treatment, VatCategory};
use crate::core::money::{amount, plain, round2};
use crate::core::{iban, wording};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub enum Profile {
    /// EN 16931 core in a ZUGFeRD / Factur-X PDF.
    #[default]
    En16931,
    Xrechnung,
}

pub const EN16931_ID: &str = "urn:cen.eu:en16931:2017";
pub const XRECHNUNG_ID: &str =
    "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0";
pub const PROCESS_ID: &str = "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0";

fn t(s: &str) -> Txt {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn address(a: &doc::Address) -> EAddress {
    EAddress {
        line1: t(&a.line1),
        line2: t(&a.line2),
        line3: None,
        city: t(&a.city),
        postcode: t(&a.postcode),
        region: t(&a.region),
        country: t(&a.country),
    }
}

fn party(p: &doc::Party, seller: bool, outside_scope: bool) -> EParty {
    let compact = |s: &str| t(&s.split_whitespace().collect::<String>());
    let vat_id = if outside_scope {
        None
    } else {
        compact(&p.vat_id)
    };
    let legal_id = t(&p.registration_id).map(|value| Scheme {
        value,
        scheme: None,
    });
    // BR-CO-26 wants one identifier. Sellers without a VAT ID or register entry
    // are identified by their tax number, which German practice accepts as BT-29.
    let ids = if seller && vat_id.is_none() && legal_id.is_none() {
        t(&p.tax_number)
            .map(|value| Scheme {
                value,
                scheme: None,
            })
            .into_iter()
            .collect()
    } else {
        vec![]
    };
    let contact = EContact {
        name: t(&p.contact_name),
        phone: t(&p.phone),
        email: t(&p.email),
    };
    EParty {
        name: t(&p.name),
        trading_name: None,
        ids,
        legal_id,
        legal_info: None,
        vat_id,
        tax_id: if seller { t(&p.tax_number) } else { None },
        endpoint: p.endpoint().map(|(value, scheme)| Scheme {
            value,
            scheme: Some(scheme),
        }),
        address: Some(address(&p.address)),
        contact: (contact != EContact::default()).then_some(contact),
    }
}

/// VAT exemption reason code (BT-121) where the list has a fitting one.
fn vatex(d: &Document, c: VatCategory) -> Option<&'static str> {
    match c {
        VatCategory::AE => Some("VATEX-EU-AE"),
        VatCategory::K => Some("VATEX-EU-IC"),
        VatCategory::G => Some("VATEX-EU-G"),
        VatCategory::O => Some("VATEX-EU-O"),
        VatCategory::E
            if d.treatment == Treatment::SmallBusiness && d.seller.address.country == "FR" =>
        {
            Some("VATEX-FR-FRANCHISE")
        }
        _ => None,
    }
}

pub fn from_document(d: &Document, profile: Profile, syntax: Syntax) -> EInvoice {
    let sums = doc::totals(d);
    let xr = profile == Profile::Xrechnung;
    let outside = d.treatment == Treatment::OutsideScope;
    let reason = wording::reason(d);
    let credit = d.kind == DocKind::CreditNote;
    let rate = |c: VatCategory, r: Decimal| (c != VatCategory::O).then(|| plain(r));

    let lines = d
        .lines
        .iter()
        .zip(&sums.lines)
        .enumerate()
        .map(|(i, (l, s))| ELine {
            id: Some((i + 1).to_string()),
            quantity: Some(plain(l.quantity.0)),
            unit: t(&l.unit),
            net: Some(amount(s.net.0)),
            allowances: if s.discount.0.is_zero() {
                vec![]
            } else {
                vec![AllowanceCharge {
                    amount: Some(amount(s.discount.0)),
                    base: Some(amount(s.gross.0)),
                    percent: Some(plain(l.discount_percent.0)),
                    reason: Some(wording::w(wording::W::Discount, d.language).into()),
                    reason_code: Some("95".into()),
                    ..AllowanceCharge::default()
                }]
            },
            price: Some(plain(l.unit_price.0)),
            name: t(&l.name),
            description: t(&l.description),
            category: Some(s.category.code().into()),
            rate: rate(s.category, s.rate.0),
            ..ELine::default()
        })
        .collect();

    let allowances = sums
        .groups
        .iter()
        .filter(|g| !g.discount.0.is_zero())
        .map(|g| {
            let by_percent = d.discount_percent.0 > Decimal::ZERO;
            AllowanceCharge {
                charge: false,
                amount: Some(amount(g.discount.0)),
                base: by_percent.then(|| amount(g.lines.0)),
                percent: by_percent.then(|| plain(d.discount_percent.0)),
                reason: Some(wording::w(wording::W::Discount, d.language).into()),
                reason_code: Some("95".into()),
                category: Some(g.category.code().into()),
                rate: rate(g.category, g.rate.0),
            }
        })
        .collect::<Vec<_>>();

    let breakdown = sums
        .groups
        .iter()
        .map(|g| {
            let exempt = !matches!(g.category, VatCategory::S | VatCategory::Z);
            Breakdown {
                taxable: Some(amount(g.taxable.0)),
                tax: Some(amount(g.tax.0)),
                category: Some(g.category.code().into()),
                // BR-DE-14 demands a rate even where BR-48 would allow leaving it out.
                rate: Some(plain(g.rate.0)),
                reason: if exempt { t(&reason) } else { None },
                reason_code: vatex(d, g.category).map(Into::into),
            }
        })
        .collect();

    let foreign = d.currency != d.home_currency;
    let mut notes: Vec<Note> = [&d.intro, &d.notes]
        .into_iter()
        .filter_map(|s| t(s))
        .map(|text| Note {
            subject: None,
            text,
        })
        .collect();
    if d.kind == DocKind::Deposit {
        let text = wording::title(d.kind, d.language).to_owned();
        notes.insert(
            0,
            Note {
                subject: None,
                text,
            },
        );
    }

    let mut terms = d.payment_terms.trim().to_owned();
    if d.skonto_days > 0 && d.skonto_percent.0 > Decimal::ZERO && !credit {
        let text = format!(
            "{} % {} {} {}",
            crate::core::money::format_min(d.skonto_percent.0, 0, d.language),
            wording::w(wording::W::Skonto, d.language),
            d.skonto_days,
            wording::days(d.language)
        );
        if !terms.is_empty() {
            terms.push('\n');
        }
        if xr {
            // BR-DE-18: machine-readable line, and the text must end with a line break.
            terms.push_str(&format!(
                "#SKONTO#TAGE={}#PROZENT={}#\n",
                d.skonto_days,
                round2(d.skonto_percent.0)
            ));
        } else {
            terms.push_str(&text);
        }
    }

    let ship = if d.treatment == Treatment::IntraEu {
        Some(address(&d.buyer.address))
    } else {
        None
    };
    let delivery = Delivery {
        name: None,
        date: t(&d.delivery_date),
        address: ship,
    };
    let period = Period {
        start: t(&d.period_start),
        end: t(&d.period_end),
    };
    let has_account = !d.bank.iban.trim().is_empty();
    let sepa = d.currency == "EUR" && iban::is_valid(&d.bank.iban);

    EInvoice {
        syntax,
        credit_note_root: credit && syntax == Syntax::Ubl,
        specification_id: Some(if xr { XRECHNUNG_ID } else { EN16931_ID }.into()),
        business_process: Some(PROCESS_ID.into()),
        number: t(&d.number),
        issue_date: t(&d.issue_date),
        type_code: Some(
            match (d.kind, xr) {
                (DocKind::CreditNote, _) => "381",
                // XRechnung lists 326 but not 386 (BR-DE-17).
                (DocKind::Deposit, true) => "326",
                (DocKind::Deposit, false) => "386",
                _ => "380",
            }
            .into(),
        ),
        currency: t(&d.currency),
        tax_currency: foreign.then(|| d.home_currency.clone()),
        due_date: if credit { None } else { t(&d.due_date) },
        buyer_reference: t(&d.buyer_reference),
        contract_reference: t(&d.contract_reference),
        order_reference: t(&d.order_reference),
        notes,
        preceding: d
            .preceding
            .iter()
            .map(|p| Preceding {
                number: t(&p.number),
                date: t(&p.date),
            })
            .collect(),
        seller: Some(party(&d.seller, true, outside)),
        buyer: Some(party(&d.buyer, false, outside)),
        delivery: (delivery != Delivery::default()).then_some(delivery),
        period: (period != Period::default()).then_some(period),
        payments: vec![if has_account {
            PaymentMeans {
                code: Some(if sepa { "58" } else { "30" }.into()),
                iban: Some(iban::clean(&d.bank.iban)),
                account_name: t(&d.bank.account_name).or_else(|| t(&d.seller.name)),
                bic: t(&iban::clean(&d.bank.bic)),
                ..PaymentMeans::default()
            }
        } else {
            // 1 = instrument not defined.
            PaymentMeans {
                code: Some("1".into()),
                ..PaymentMeans::default()
            }
        }],
        remittance: t(&d.number),
        terms: (!terms.trim().is_empty()).then_some(terms),
        totals: Some(ETotals {
            lines: Some(amount(sums.line_total.0)),
            allowances: (!allowances.is_empty()).then(|| amount(sums.discount.0)),
            charges: None,
            net: Some(amount(sums.net.0)),
            tax: Some(amount(sums.tax.0)),
            tax_count: 1,
            tax_accounting: foreign.then(|| amount(sums.home_tax.0)),
            gross: Some(amount(sums.gross.0)),
            prepaid: None,
            rounding: None,
            due: Some(amount(sums.gross.0)),
        }),
        allowances,
        breakdown,
        lines,
        ..EInvoice::default()
    }
}
