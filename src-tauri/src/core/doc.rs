// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The document as the user edits it, and its totals.

use super::money::{Dec, percent_of, round2};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default, Hash)]
#[serde(rename_all = "camelCase")]
pub enum DocKind {
    Quote,
    #[default]
    Invoice,
    Deposit,
    CreditNote,
}

impl DocKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quote => "quote",
            Self::Invoice => "invoice",
            Self::Deposit => "deposit",
            Self::CreditNote => "creditNote",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Quote, Self::Invoice, Self::Deposit, Self::CreditNote]
            .into_iter()
            .find(|k| k.as_str() == s)
    }
    /// Quotes are offers, not tax documents.
    pub fn is_fiscal(self) -> bool {
        self != Self::Quote
    }
    pub fn sign(self) -> Decimal {
        if self == Self::CreditNote {
            Decimal::NEGATIVE_ONE
        } else {
            Decimal::ONE
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    De,
    Fr,
}

/// How VAT applies to the whole document.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub enum Treatment {
    /// Rates are chosen on each line.
    #[default]
    Domestic,
    SmallBusiness,
    ReverseCharge,
    IntraEu,
    Export,
    Exempt,
    OutsideScope,
}

/// EN 16931 VAT category codes (UNCL 5305 subset) that Billwright can issue.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Type, PartialOrd, Ord)]
pub enum VatCategory {
    S,
    Z,
    E,
    AE,
    K,
    G,
    O,
}

impl VatCategory {
    pub fn code(self) -> &'static str {
        match self {
            Self::S => "S",
            Self::Z => "Z",
            Self::E => "E",
            Self::AE => "AE",
            Self::K => "K",
            Self::G => "G",
            Self::O => "O",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Address {
    pub line1: String,
    pub line2: String,
    pub postcode: String,
    pub city: String,
    pub region: String,
    pub country: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Party {
    pub name: String,
    pub address: Address,
    pub vat_id: String,
    pub tax_number: String,
    /// Commercial register number or SIREN.
    pub registration_id: String,
    pub contact_name: String,
    pub phone: String,
    pub email: String,
    /// Electronic address (BT-34 / BT-49) and its EAS scheme.
    pub endpoint_id: String,
    pub endpoint_scheme: String,
}

impl Party {
    /// The electronic address, falling back to the e-mail address with scheme `EM`.
    pub fn endpoint(&self) -> Option<(String, String)> {
        let id = self.endpoint_id.trim();
        if !id.is_empty() {
            let scheme = self.endpoint_scheme.trim();
            return Some((
                id.into(),
                if scheme.is_empty() {
                    "EM".into()
                } else {
                    scheme.into()
                },
            ));
        }
        let mail = self.email.trim();
        (!mail.is_empty()).then(|| (mail.into(), "EM".into()))
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Bank {
    pub account_name: String,
    pub iban: String,
    pub bic: String,
    pub bank_name: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Line {
    pub id: String,
    pub name: String,
    pub description: String,
    pub quantity: Dec,
    /// UN/ECE Recommendation 20 unit code.
    pub unit: String,
    pub unit_price: Dec,
    pub discount_percent: Dec,
    pub vat_rate: Dec,
    pub vat_exempt: bool,
}

impl Default for Line {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            quantity: Dec(Decimal::ONE),
            unit: "C62".into(),
            unit_price: Dec::default(),
            discount_percent: Dec::default(),
            vat_rate: Dec::default(),
            vat_exempt: false,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Reference {
    pub document_id: String,
    pub number: String,
    pub date: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub enum Template {
    /// Centred, engraved letterhead.
    #[default]
    Engraved,
    /// Ruled like an account book.
    Ledger,
    /// Quiet and modern, set in the sans.
    Plain,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Document {
    pub kind: DocKind,
    pub number: String,
    pub issue_date: String,
    pub due_date: String,
    pub delivery_date: String,
    pub period_start: String,
    pub period_end: String,
    pub language: Lang,
    pub template: Template,
    pub currency: String,
    pub home_currency: String,
    /// Home currency units for one unit of the document currency.
    pub fx_rate: Dec,
    pub seller: Party,
    pub bank: Bank,
    pub buyer: Party,
    pub buyer_reference: String,
    pub order_reference: String,
    pub contract_reference: String,
    pub treatment: Treatment,
    /// Empty means the standard wording for the treatment and language.
    pub exemption_reason: String,
    pub lines: Vec<Line>,
    pub discount_percent: Dec,
    pub discount_amount: Dec,
    pub intro: String,
    pub notes: String,
    pub payment_terms: String,
    pub skonto_days: u32,
    pub skonto_percent: Dec,
    pub preceding: Vec<Reference>,
    pub show_epc: bool,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            kind: DocKind::Invoice,
            number: String::new(),
            issue_date: String::new(),
            due_date: String::new(),
            delivery_date: String::new(),
            period_start: String::new(),
            period_end: String::new(),
            language: Lang::En,
            template: Template::Engraved,
            currency: "EUR".into(),
            home_currency: "EUR".into(),
            fx_rate: Dec(Decimal::ONE),
            seller: Party::default(),
            bank: Bank::default(),
            buyer: Party::default(),
            buyer_reference: String::new(),
            order_reference: String::new(),
            contract_reference: String::new(),
            treatment: Treatment::Domestic,
            exemption_reason: String::new(),
            lines: vec![],
            discount_percent: Dec::default(),
            discount_amount: Dec::default(),
            intro: String::new(),
            notes: String::new(),
            payment_terms: String::new(),
            skonto_days: 0,
            skonto_percent: Dec::default(),
            preceding: vec![],
            show_epc: true,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LineTotal {
    pub gross: Dec,
    pub discount: Dec,
    pub net: Dec,
    pub category: VatCategory,
    pub rate: Dec,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VatGroup {
    pub category: VatCategory,
    pub rate: Dec,
    pub lines: Dec,
    pub discount: Dec,
    pub taxable: Dec,
    pub tax: Dec,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub lines: Vec<LineTotal>,
    pub groups: Vec<VatGroup>,
    pub line_total: Dec,
    pub discount: Dec,
    pub net: Dec,
    pub tax: Dec,
    pub gross: Dec,
    /// VAT and gross in the home currency, for the books and BT-111.
    pub home_net: Dec,
    pub home_tax: Dec,
    pub home_gross: Dec,
}

pub fn line_vat(doc: &Document, line: &Line) -> (VatCategory, Decimal) {
    match doc.treatment {
        Treatment::Domestic if line.vat_exempt => (VatCategory::E, Decimal::ZERO),
        Treatment::Domestic if line.vat_rate.0 > Decimal::ZERO => {
            (VatCategory::S, line.vat_rate.0.normalize())
        }
        Treatment::Domestic => (VatCategory::Z, Decimal::ZERO),
        Treatment::SmallBusiness | Treatment::Exempt => (VatCategory::E, Decimal::ZERO),
        Treatment::ReverseCharge => (VatCategory::AE, Decimal::ZERO),
        Treatment::IntraEu => (VatCategory::K, Decimal::ZERO),
        Treatment::Export => (VatCategory::G, Decimal::ZERO),
        Treatment::OutsideScope => (VatCategory::O, Decimal::ZERO),
    }
}

/// Split `total` over `weights` so the parts add up to it exactly (largest remainder).
pub fn allocate(total: Decimal, weights: &[Decimal]) -> Vec<Decimal> {
    let sum: Decimal = weights.iter().sum();
    if sum.is_zero() || weights.is_empty() {
        return weights.iter().map(|_| Decimal::ZERO).collect();
    }
    let cent = Decimal::new(1, 2);
    let exact: Vec<Decimal> = weights.iter().map(|w| total * w / sum).collect();
    let mut parts: Vec<Decimal> = exact
        .iter()
        .map(|e| e.round_dp_with_strategy(2, rust_decimal::RoundingStrategy::ToNegativeInfinity))
        .collect();
    let mut left = total - parts.iter().sum::<Decimal>();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| {
        (exact[b] - parts[b])
            .cmp(&(exact[a] - parts[a]))
            .then(a.cmp(&b))
    });
    for i in order.into_iter().cycle() {
        if left < cent {
            break;
        }
        parts[i] += cent;
        left -= cent;
    }
    parts.into_iter().map(round2).collect()
}

pub fn totals(doc: &Document) -> Totals {
    let lines: Vec<LineTotal> = doc
        .lines
        .iter()
        .map(|l| {
            let gross = round2(l.quantity.0 * l.unit_price.0);
            let discount = percent_of(gross, l.discount_percent.0);
            let (category, rate) = line_vat(doc, l);
            LineTotal {
                gross: Dec(gross),
                discount: Dec(discount),
                net: Dec(gross - discount),
                category,
                rate: Dec(rate),
            }
        })
        .collect();

    let mut groups: Vec<VatGroup> = vec![];
    for l in &lines {
        match groups
            .iter_mut()
            .find(|g| g.category == l.category && g.rate == l.rate)
        {
            Some(g) => g.lines.0 += l.net.0,
            None => groups.push(VatGroup {
                category: l.category,
                rate: l.rate,
                lines: l.net,
                discount: Dec::default(),
                taxable: Dec::default(),
                tax: Dec::default(),
            }),
        }
    }
    groups.sort_by(|a, b| b.rate.cmp(&a.rate).then(a.category.cmp(&b.category)));

    let line_total: Decimal = lines.iter().map(|l| l.net.0).sum();
    let discounts: Vec<Decimal> = if doc.discount_percent.0 > Decimal::ZERO {
        groups
            .iter()
            .map(|g| percent_of(g.lines.0, doc.discount_percent.0))
            .collect()
    } else if !doc.discount_amount.0.is_zero() {
        let w: Vec<Decimal> = groups.iter().map(|g| g.lines.0).collect();
        allocate(round2(doc.discount_amount.0), &w)
    } else {
        groups.iter().map(|_| Decimal::ZERO).collect()
    };
    for (g, d) in groups.iter_mut().zip(&discounts) {
        g.discount = Dec(round2(*d));
        g.taxable = Dec(round2(g.lines.0 - d));
        g.tax = Dec(percent_of(g.taxable.0, g.rate.0));
    }
    let discount: Decimal = discounts.iter().sum();
    let net = round2(line_total - discount);
    let tax = round2(groups.iter().map(|g| g.tax.0).sum());
    let fx = if doc.currency == doc.home_currency {
        Decimal::ONE
    } else {
        doc.fx_rate.0
    };
    let (home_net, home_tax) = (round2(net * fx), round2(tax * fx));
    Totals {
        lines,
        groups,
        line_total: Dec(round2(line_total)),
        discount: Dec(round2(discount)),
        net: Dec(net),
        tax: Dec(tax),
        gross: Dec(net + tax),
        home_net: Dec(home_net),
        home_tax: Dec(home_tax),
        home_gross: Dec(home_net + home_tax),
    }
}

/// VAT per group in the home currency, adding up to the document's home VAT.
pub fn home_groups(doc: &Document, t: &Totals) -> Vec<(VatCategory, Decimal, Decimal, Decimal)> {
    let fx = if doc.currency == doc.home_currency {
        Decimal::ONE
    } else {
        doc.fx_rate.0
    };
    let mut out: Vec<_> = t
        .groups
        .iter()
        .map(|g| {
            (
                g.category,
                g.rate.0,
                round2(g.taxable.0 * fx),
                round2(g.tax.0 * fx),
            )
        })
        .collect();
    let dn = t.home_net.0 - out.iter().map(|g| g.2).sum::<Decimal>();
    let dt = t.home_tax.0 - out.iter().map(|g| g.3).sum::<Decimal>();
    if let Some(first) = out.first_mut() {
        first.2 += dn;
        first.3 += dt;
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::str::FromStr;

    pub fn d(s: &str) -> Dec {
        Dec(Decimal::from_str(s).unwrap())
    }
    pub fn line(q: &str, p: &str, rate: &str) -> Line {
        Line {
            name: "Work".into(),
            quantity: d(q),
            unit_price: d(p),
            vat_rate: d(rate),
            ..Line::default()
        }
    }
    fn doc(lines: Vec<Line>) -> Document {
        Document {
            lines,
            ..Document::default()
        }
    }

    #[test]
    fn several_rates() {
        let t = totals(&doc(vec![
            line("3", "33.33", "19"),
            line("1", "10", "7"),
            line("2", "0.005", "19"),
            line("1", "5", "0"),
        ]));
        assert_eq!(t.lines[0].net, d("99.99"));
        assert_eq!(t.lines[2].net, d("0.01"));
        assert_eq!(t.groups.len(), 3);
        assert_eq!(
            (t.groups[0].taxable, t.groups[0].tax),
            (d("100.00"), d("19.00"))
        );
        assert_eq!(
            (t.groups[1].taxable, t.groups[1].tax),
            (d("10.00"), d("0.70"))
        );
        assert_eq!(t.groups[2].category, VatCategory::Z);
        assert_eq!(
            (t.net, t.tax, t.gross),
            (d("115.00"), d("19.70"), d("134.70"))
        );
    }

    #[test]
    fn tax_is_per_group_not_per_line() {
        // Three lines of 0.03 at 19 %: per line 0.01 each, per group 0.02.
        let t = totals(&doc(vec![line("1", "0.03", "19"); 3]));
        assert_eq!(t.tax, d("0.02"));
    }

    #[test]
    fn equal_rates_written_differently_share_a_group() {
        let t = totals(&doc(vec![line("1", "1", "19"), line("1", "1", "19.00")]));
        assert_eq!(t.groups.len(), 1);
    }

    #[test]
    fn line_and_document_discounts() {
        let mut l = line("7", "19.99", "19");
        l.discount_percent = d("12.5");
        let mut x = doc(vec![l, line("1", "50", "7")]);
        x.discount_percent = d("3");
        let t = totals(&x);
        assert_eq!(
            (t.lines[0].gross, t.lines[0].discount),
            (d("139.93"), d("17.49"))
        );
        assert_eq!(t.lines[0].net, d("122.44"));
        assert_eq!(t.discount, d("5.17"));
        assert_eq!(t.net, d("167.27"));
        assert_eq!(t.gross.0, t.net.0 + t.tax.0);
    }

    #[test]
    fn fixed_discount_is_split_without_losing_a_cent() {
        let mut x = doc(vec![
            line("1", "10", "19"),
            line("1", "10", "7"),
            line("1", "10", "0"),
        ]);
        x.discount_amount = d("10");
        let t = totals(&x);
        assert_eq!(t.discount, d("10.00"));
        assert_eq!(
            t.groups.iter().map(|g| g.discount.0).sum::<Decimal>(),
            d("10").0
        );
        assert_eq!(t.net, d("20.00"));
    }

    #[test]
    fn allocation_always_adds_up() {
        for cents in 0..400 {
            let total = Decimal::new(cents, 2);
            let w = ["12.31", "7.77", "0.01", "99.99"].map(|s| d(s).0);
            let p = allocate(total, &w);
            assert_eq!(p.iter().sum::<Decimal>(), total);
        }
        let n = allocate(d("-10.01").0, &[d("1").0, d("1").0, d("1").0]);
        assert_eq!(n.iter().sum::<Decimal>(), d("-10.01").0);
        assert_eq!(allocate(d("5").0, &[]), Vec::<Decimal>::new());
        assert_eq!(allocate(d("5").0, &[Decimal::ZERO]), vec![Decimal::ZERO]);
    }

    #[test]
    fn special_treatments_charge_no_vat() {
        for (tr, cat) in [
            (Treatment::SmallBusiness, VatCategory::E),
            (Treatment::ReverseCharge, VatCategory::AE),
            (Treatment::IntraEu, VatCategory::K),
            (Treatment::Export, VatCategory::G),
            (Treatment::Exempt, VatCategory::E),
            (Treatment::OutsideScope, VatCategory::O),
        ] {
            let mut x = doc(vec![line("1", "100", "19"), line("1", "50", "7")]);
            x.treatment = tr;
            let t = totals(&x);
            assert_eq!(t.groups.len(), 1, "{tr:?}");
            assert_eq!(t.groups[0].category, cat);
            assert_eq!((t.tax, t.gross), (d("0.00"), d("150.00")));
        }
    }

    #[test]
    fn exempt_and_standard_lines_mix() {
        let mut e = line("1", "40", "19");
        e.vat_exempt = true;
        let t = totals(&doc(vec![e, line("1", "60", "19")]));
        assert_eq!(t.tax, d("11.40"));
        assert_eq!(t.groups.len(), 2);
    }

    #[test]
    fn deposit_deduction_lines_reduce_vat() {
        let t = totals(&doc(vec![line("1", "1000", "19"), line("-1", "300", "19")]));
        assert_eq!(
            (t.net, t.tax, t.gross),
            (d("700.00"), d("133.00"), d("833.00"))
        );
    }

    #[test]
    fn foreign_currency_books_in_home_currency() {
        let mut x = doc(vec![line("1", "99.99", "19"), line("1", "33.33", "7")]);
        x.currency = "CHF".into();
        x.fx_rate = d("1.0637");
        let t = totals(&x);
        assert_eq!(t.home_net, d("141.81"));
        let g = home_groups(&x, &t);
        assert_eq!(g.iter().map(|g| g.2).sum::<Decimal>(), t.home_net.0);
        assert_eq!(g.iter().map(|g| g.3).sum::<Decimal>(), t.home_tax.0);
    }

    #[test]
    fn empty_document_is_zero() {
        let t = totals(&doc(vec![]));
        assert_eq!(t.gross, d("0.00"));
        assert!(t.groups.is_empty());
    }
}
