// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Documents made from other documents: invoice from quote, deposit, final invoice, credit note.

use super::doc::{DocKind, Document, Lang, Line, Reference, Treatment, VatCategory, totals};
use super::money::{Dec, percent_of, plain, round2};
use rust_decimal::Decimal;

fn fresh(d: &Document, kind: DocKind) -> Document {
    let mut out = d.clone();
    out.kind = kind;
    out.number.clear();
    out.issue_date.clear();
    out.due_date.clear();
    out.preceding.clear();
    out
}

pub fn duplicate(d: &Document) -> Document {
    let mut out = fresh(d, d.kind);
    out.delivery_date.clear();
    out.period_start.clear();
    out.period_end.clear();
    if d.kind == DocKind::CreditNote {
        out.kind = DocKind::Invoice;
    }
    out
}

pub fn invoice_from_quote(q: &Document) -> Document {
    let mut out = fresh(q, DocKind::Invoice);
    out.intro.clear();
    out
}

fn deposit_text(l: Lang, percent: Option<Decimal>, quote: &str) -> String {
    let pct = percent.map(|p| super::money::format_min(p, 0, l));
    match (l, pct) {
        (Lang::En, Some(p)) => format!("Deposit of {p}% on quote {quote}"),
        (Lang::En, None) => format!("Deposit on quote {quote}"),
        (Lang::De, Some(p)) => format!("Anzahlung {p} % zum Angebot {quote}"),
        (Lang::De, None) => format!("Anzahlung zum Angebot {quote}"),
        (Lang::Fr, Some(p)) => format!("Acompte de {p} % sur le devis {quote}"),
        (Lang::Fr, None) => format!("Acompte sur le devis {quote}"),
    }
}

/// How much of the quote the deposit asks for.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", tag = "by", content = "value")]
pub enum Share {
    Percent(Dec),
    /// Net amount in the quote's currency.
    Net(Dec),
}

/// One line per VAT rate, so the deposit carries the same VAT mix as the work.
pub fn deposit_from_quote(q: &Document, share: Share) -> Result<Document, String> {
    let t = totals(q);
    if t.net.0 <= Decimal::ZERO {
        return Err("The quote has no amount to take a deposit from.".into());
    }
    let weights: Vec<Decimal> = t.groups.iter().map(|g| g.taxable.0).collect();
    let (parts, pct): (Vec<Decimal>, _) = match share {
        Share::Percent(p) if p.0 > Decimal::ZERO && p.0 <= Decimal::ONE_HUNDRED => (
            weights.iter().map(|w| percent_of(*w, p.0)).collect(),
            Some(p.0),
        ),
        Share::Net(n) if n.0 > Decimal::ZERO && n.0 <= t.net.0 => {
            (super::doc::allocate(round2(n.0), &weights), None)
        }
        _ => return Err("A deposit must be more than zero and no more than the quote.".into()),
    };
    let mut out = fresh(q, DocKind::Deposit);
    out.discount_percent = Dec::default();
    out.discount_amount = Dec::default();
    out.intro.clear();
    out.lines = t
        .groups
        .iter()
        .zip(parts)
        .filter(|(_, p)| !p.is_zero())
        .enumerate()
        .map(|(i, (g, p))| Line {
            id: format!("d{i}"),
            name: deposit_text(q.language, pct, &q.number),
            unit_price: Dec(p),
            vat_rate: g.rate,
            vat_exempt: g.category == VatCategory::E && q.treatment == Treatment::Domestic,
            ..Line::default()
        })
        .collect();
    Ok(out)
}

/// The final invoice: the whole quote, less every deposit already invoiced, rate by rate.
pub fn final_invoice(q: &Document, deposits: &[(String, Document)]) -> Document {
    let mut out = invoice_from_quote(q);
    // A discount on the whole document would also shrink the deducted deposits,
    // so it moves onto the lines it belongs to.
    let t = totals(q);
    if !t.discount.0.is_zero() {
        out.discount_percent = Dec::default();
        out.discount_amount = Dec::default();
        for (i, g) in t
            .groups
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.discount.0.is_zero())
        {
            out.lines.push(Line {
                id: format!("r{i}"),
                name: match q.language {
                    Lang::En => "Discount",
                    Lang::De => "Rabatt",
                    Lang::Fr => "Remise",
                }
                .into(),
                quantity: Dec(Decimal::NEGATIVE_ONE),
                unit_price: g.discount,
                vat_rate: g.rate,
                vat_exempt: g.category == VatCategory::E && q.treatment == Treatment::Domestic,
                ..Line::default()
            });
        }
    }
    for (n, (id, dep)) in deposits.iter().enumerate() {
        for (i, g) in totals(dep).groups.iter().enumerate() {
            let on = super::wording::date(&dep.issue_date, q.language);
            out.lines.push(Line {
                id: format!("a{n}-{i}"),
                name: match q.language {
                    Lang::En => format!("Less deposit invoice {} of {on}", dep.number),
                    Lang::De => format!("Abzüglich Anzahlungsrechnung {} vom {on}", dep.number),
                    Lang::Fr => format!("Déduction de la facture d’acompte {} du {on}", dep.number),
                },
                quantity: Dec(Decimal::NEGATIVE_ONE),
                unit_price: g.taxable,
                vat_rate: g.rate,
                vat_exempt: g.category == VatCategory::E && dep.treatment == Treatment::Domestic,
                ..Line::default()
            });
        }
        out.preceding.push(Reference {
            document_id: id.clone(),
            number: dep.number.clone(),
            date: dep.issue_date.clone(),
        });
    }
    out
}

pub fn credit_note(id: &str, inv: &Document) -> Document {
    let mut out = fresh(inv, DocKind::CreditNote);
    out.intro.clear();
    out.payment_terms.clear();
    out.skonto_days = 0;
    out.skonto_percent = Dec::default();
    out.show_epc = false;
    out.preceding = vec![Reference {
        document_id: id.into(),
        number: inv.number.clone(),
        date: inv.issue_date.clone(),
    }];
    out
}

/// `credited` is the gross already credited on the same invoice.
pub fn check_credit(note: &Document, inv: &Document, credited: Decimal) -> Result<(), String> {
    let (n, i) = (totals(note), totals(inv));
    if note.currency != inv.currency {
        return Err("A credit note must use the currency of the invoice it corrects.".into());
    }
    if n.gross.0 <= Decimal::ZERO {
        return Err(
            "The credit note has no amount. Enter what you are taking back as positive amounts."
                .into(),
        );
    }
    let left = i.gross.0 - credited;
    if n.gross.0 > left {
        return Err(format!(
            "This credit note is larger than what is left of invoice {}. At most {} {} can still be credited.",
            inv.number,
            super::money::amount(left),
            inv.currency
        ));
    }
    for g in &n.groups {
        let of = i
            .groups
            .iter()
            .find(|x| x.category == g.category && x.rate == g.rate);
        if of.is_none_or(|x| x.taxable.0 < g.taxable.0) {
            return Err(format!(
                "The credit note takes back more at {} % VAT than invoice {} charged. Check the VAT rates of its lines.",
                plain(g.rate.0),
                inv.number
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::doc::tests::{d, line};

    fn quote() -> Document {
        Document {
            kind: DocKind::Quote,
            number: "AN-1".into(),
            issue_date: "2026-09-01".into(),
            lines: vec![line("10", "95", "19"), line("3", "24.90", "7")],
            discount_percent: d("2.5"),
            ..Document::default()
        }
    }

    #[test]
    fn deposits_and_final_invoice_add_up_to_the_quote() {
        let q = quote();
        let whole = totals(&q);
        for share in [
            Share::Percent(d("30")),
            Share::Percent(d("33.333")),
            Share::Net(d("250.01")),
        ] {
            let mut a = deposit_from_quote(&q, share).unwrap();
            a.number = "RE-1".into();
            a.issue_date = "2026-09-02".into();
            let f = final_invoice(&q, &[("x".into(), a.clone())]);
            let (ta, tf) = (totals(&a), totals(&f));
            assert_eq!(ta.net.0 + tf.net.0, whole.net.0, "{share:?}");
            assert!(
                (ta.tax.0 + tf.tax.0 - whole.tax.0).abs() <= Decimal::new(2, 2),
                "{share:?}"
            );
            assert_eq!(f.preceding[0].number, "RE-1");
            assert_eq!(ta.groups.len(), 2);
        }
    }

    #[test]
    fn impossible_deposits_are_refused() {
        for s in [
            Share::Percent(d("0")),
            Share::Percent(d("101")),
            Share::Net(d("-1")),
            Share::Net(d("99999")),
        ] {
            assert!(deposit_from_quote(&quote(), s).is_err());
        }
        assert!(deposit_from_quote(&Document::default(), Share::Percent(d("10"))).is_err());
    }

    #[test]
    fn credit_never_exceeds_the_invoice() {
        let mut inv = quote();
        inv.kind = DocKind::Invoice;
        inv.number = "RE-9".into();
        let gross = totals(&inv).gross.0;
        let note = credit_note("id", &inv);
        assert_eq!(note.preceding[0].number, "RE-9");
        assert!(check_credit(&note, &inv, Decimal::ZERO).is_ok());
        assert!(check_credit(&note, &inv, Decimal::ONE).is_err());
        let mut part = note.clone();
        part.lines.truncate(1);
        part.lines[0].quantity = d("1");
        assert!(check_credit(&part, &inv, Decimal::ZERO).is_ok());
        assert!(check_credit(&part, &inv, gross).is_err());
        part.lines[0].vat_rate = d("7");
        part.lines[0].unit_price = d("500");
        assert!(
            check_credit(&part, &inv, Decimal::ZERO).is_err(),
            "more at 7 % than charged"
        );
        part.lines.clear();
        assert!(check_credit(&part, &inv, Decimal::ZERO).is_err(), "empty");
    }

    #[test]
    fn copies_start_unnumbered() {
        let mut inv = quote();
        inv.kind = DocKind::Invoice;
        for d in [
            duplicate(&inv),
            invoice_from_quote(&quote()),
            credit_note("x", &inv),
        ] {
            assert!(d.number.is_empty() && d.issue_date.is_empty() && d.due_date.is_empty());
        }
    }
}
