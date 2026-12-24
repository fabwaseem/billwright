// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! A faulty e-invoice of one's own, written again as a draft that can be issued properly.

use super::doc::{Document, Lang, Line, Treatment, totals};
use super::einvoice::model::{EInvoice, EParty};
use super::money::{Dec, parse};
use rust_decimal::Decimal;

fn dec(s: Option<&String>) -> Option<Decimal> {
    s.and_then(|s| parse(s.trim()))
}
fn text(s: Option<&String>) -> String {
    s.map(|s| s.trim().to_owned()).unwrap_or_default()
}

fn party(e: &EParty) -> super::doc::Party {
    let a = e.address.as_ref();
    let c = e.contact.as_ref();
    super::doc::Party {
        name: text(e.name.as_ref()),
        address: super::doc::Address {
            line1: text(a.and_then(|a| a.line1.as_ref())),
            line2: text(a.and_then(|a| a.line2.as_ref())),
            postcode: text(a.and_then(|a| a.postcode.as_ref())),
            city: text(a.and_then(|a| a.city.as_ref())),
            region: text(a.and_then(|a| a.region.as_ref())),
            country: text(a.and_then(|a| a.country.as_ref())).to_uppercase(),
        },
        vat_id: text(e.vat_id.as_ref()).replace(' ', "").to_uppercase(),
        tax_number: text(e.tax_id.as_ref()),
        contact_name: text(c.and_then(|c| c.name.as_ref())),
        phone: text(c.and_then(|c| c.phone.as_ref())),
        email: text(c.and_then(|c| c.email.as_ref())),
        ..super::doc::Party::default()
    }
}

/// The draft, and what the reader should look at because it could not be carried over as it was.
pub fn rewrite(e: &EInvoice, base: Document) -> Result<(Document, Vec<String>), String> {
    if matches!(e.type_code.as_deref(), Some("381")) || e.credit_note_root {
        return Err(
            "This is a credit note. Open the invoice it belongs to and choose Credit note there."
                .into(),
        );
    }
    if e.lines.is_empty() {
        return Err("The file holds no invoice lines, so there is nothing to carry over.".into());
    }
    let mut look = vec![];
    let mut d = base;
    let small = |c: Option<&String>| c.is_some_and(|c| c == "E" || c == "O");
    let all = |c: &str| e.lines.iter().all(|l| l.category.as_deref() == Some(c));
    d.treatment = if all("AE") {
        Treatment::ReverseCharge
    } else if all("K") {
        Treatment::IntraEu
    } else if all("G") {
        Treatment::Export
    } else if all("O") {
        Treatment::OutsideScope
    } else if all("E") && d.treatment != Treatment::SmallBusiness {
        Treatment::Exempt
    } else if all("E") {
        Treatment::SmallBusiness
    } else {
        Treatment::Domestic
    };
    d.lines = e
        .lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let no = i + 1;
            let quantity = dec(l.quantity.as_ref()).filter(|q| !q.is_zero()).unwrap_or_else(|| {
                look.push(format!("Line {no} named no quantity. It is set to 1."));
                Decimal::ONE
            });
            let per = dec(l.base_quantity.as_ref()).filter(|q| !q.is_zero()).unwrap_or(Decimal::ONE);
            let price = dec(l.price.as_ref()).map(|p| p / per);
            let net = dec(l.net.as_ref());
            // The line total is what the client was asked for, so it decides.
            let unit_price = match (price, net) {
                (Some(p), Some(n)) if (p * quantity).round_dp(2) == n.round_dp(2) => p,
                (_, Some(n)) => {
                    let p = (n / quantity).round_dp(6);
                    look.push(format!(
                        "Line {no}: price and quantity did not give the line total of {n}. The price now follows the total."
                    ));
                    p
                }
                (Some(p), None) => p,
                (None, None) => {
                    look.push(format!("Line {no} has no price."));
                    Decimal::ZERO
                }
            };
            let rate = dec(l.rate.as_ref()).unwrap_or_else(|| {
                if !small(l.category.as_ref()) && l.category.as_deref().is_none_or(|c| c == "S") {
                    look.push(format!("Line {no} named no VAT rate."));
                }
                Decimal::ZERO
            });
            let mut name = text(l.name.as_ref());
            if name.is_empty() {
                name = text(l.description.as_ref());
            }
            Line {
                description: Some(text(l.description.as_ref())).filter(|x| *x != name).unwrap_or_default(),
                name,
                quantity: Dec(quantity.normalize()),
                unit: Some(text(l.unit.as_ref())).filter(|u| !u.is_empty()).unwrap_or_else(|| "C62".into()),
                unit_price: Dec(unit_price.normalize()),
                vat_rate: Dec(rate.normalize()),
                vat_exempt: d.treatment == Treatment::Domestic && l.category.as_deref() == Some("E"),
                ..Line::default()
            }
        })
        .collect();
    let mut off = Decimal::ZERO;
    for a in &e.allowances {
        let Some(v) = dec(a.amount.as_ref()) else {
            continue;
        };
        if a.charge {
            d.lines.push(Line {
                name: Some(text(a.reason.as_ref()))
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| "Extra charge".into()),
                quantity: Dec(Decimal::ONE),
                unit: "LS".into(),
                unit_price: Dec(v),
                vat_rate: Dec(dec(a.rate.as_ref()).unwrap_or_default()),
                ..Line::default()
            });
            look.push(format!("A charge of {v} became a line of its own."));
        } else {
            off += v;
        }
    }
    d.discount_amount = Dec(off);
    if let Some(b) = &e.buyer {
        d.buyer = party(b);
    }
    d.issue_date.clear();
    d.due_date.clear();
    if let Some(on) = e.delivery.as_ref().and_then(|x| x.date.clone()) {
        d.delivery_date = on;
    }
    if let Some(p) = &e.period {
        d.period_start = text(p.start.as_ref());
        d.period_end = text(p.end.as_ref());
    }
    d.currency = Some(text(e.currency.as_ref()))
        .filter(|c| c.len() == 3)
        .unwrap_or(d.currency);
    d.buyer_reference = text(e.buyer_reference.as_ref());
    d.order_reference = text(e.order_reference.as_ref());
    d.contract_reference = text(e.contract_reference.as_ref());
    d.language = match d.buyer.address.country.as_str() {
        "DE" | "AT" | "LI" => Lang::De,
        "FR" => Lang::Fr,
        _ => d.language,
    };
    let old = text(e.number.as_ref());
    if !old.is_empty() {
        d.notes = match d.language {
            Lang::De => format!("Ersetzt die Datei zu Rechnung {old}."),
            Lang::Fr => format!("Remplace le fichier de la facture {old}."),
            Lang::En => format!("Replaces the file of invoice {old}."),
        };
    }
    let gross = totals(&d).gross.0;
    if let Some(t) = e.totals.as_ref().and_then(|t| dec(t.gross.as_ref()))
        && t.round_dp(2) != gross.round_dp(2)
    {
        look.push(format!(
            "The old file asked for {t}. Its lines give {gross}."
        ));
    }
    if e.totals
        .as_ref()
        .and_then(|t| dec(t.prepaid.as_ref()))
        .is_some_and(|p| !p.is_zero())
    {
        look.push("The old file took off a payment made in advance. Record it here as a payment after issuing.".into());
    }
    Ok((d, look))
}

#[cfg(test)]
mod tests {
    use super::super::einvoice::model::{ELine, ETotals};
    use super::*;

    fn line(q: &str, p: &str, n: &str, rate: &str) -> ELine {
        let t = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        ELine {
            name: t("Work"),
            quantity: t(q),
            price: t(p),
            net: t(n),
            rate: t(rate),
            category: t("S"),
            ..ELine::default()
        }
    }

    #[test]
    fn a_file_whose_sums_are_wrong() {
        let e = EInvoice {
            number: Some("R-12".into()),
            type_code: Some("380".into()),
            lines: vec![
                line("3", "33.33", "100.00", "19"),
                line("2", "10", "20.00", "7"),
            ],
            totals: Some(ETotals {
                gross: Some("139.99".into()),
                ..ETotals::default()
            }),
            ..EInvoice::default()
        };
        let (d, look) = rewrite(
            &e,
            Document {
                language: Lang::De,
                ..Document::default()
            },
        )
        .unwrap();
        let t = totals(&d);
        assert_eq!(t.net.0.to_string(), "120.00");
        assert_eq!(t.gross.0.to_string(), "140.40");
        assert!(look[0].starts_with("Line 1"), "{look:?}");
        assert!(look.iter().any(|l| l.contains("139.99")), "{look:?}");
        assert!(d.issue_date.is_empty(), "it is dated when it is written");
    }

    #[test]
    fn credit_notes_and_empty_files_are_refused() {
        let mut e = EInvoice {
            type_code: Some("381".into()),
            lines: vec![line("1", "1", "1", "19")],
            ..EInvoice::default()
        };
        assert!(rewrite(&e, Document::default()).is_err());
        e.type_code = None;
        e.lines.clear();
        assert!(rewrite(&e, Document::default()).is_err());
    }
}
