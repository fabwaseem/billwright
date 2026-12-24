// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The German advance VAT return (USt 1 A), box by box, with the documents behind every
//! number. The box numbers (Kennzahlen) follow the form for 2026. Billwright fills in
//! what it knows; it does not send anything and does not replace advice.

use super::books::{Basis, Booked, Expense, Purchase, moves};
use super::doc::{DocKind, Treatment, VatCategory};
use super::money::{Dec, percent_of, round2};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;

/// How often the return is due.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Filing {
    Month,
    #[default]
    Quarter,
}

pub const EU: [&str; 27] = [
    "AT", "BE", "BG", "HR", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Proof {
    /// Document or expense.
    pub id: String,
    pub expense: bool,
    pub number: String,
    pub party: String,
    pub date: String,
    pub base: Dec,
    pub tax: Dec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VatBox {
    /// Box for the net amount. Empty when the form asks for the tax alone.
    pub base_box: String,
    /// Box for the tax. Empty when the form works it out itself.
    pub tax_box: String,
    pub label: String,
    /// Whole euros, as the form wants them.
    pub base: Option<Dec>,
    pub tax: Option<Dec>,
    /// Tax you can take off, rather than tax you owe.
    pub deduct: bool,
    pub proofs: Vec<Proof>,
}

/// One line of the recapitulative statement (Zusammenfassende Meldung).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EuSale {
    pub vat_id: String,
    pub client: String,
    pub goods: bool,
    /// Whole euros.
    pub amount: Dec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VatSheet {
    pub from: String,
    pub to: String,
    pub boxes: Vec<VatBox>,
    /// Box 83. Negative when money comes back.
    pub payable: Dec,
    /// The same to the cent of every document. It differs from box 83 by rounding only.
    pub exact: Dec,
    pub eu_sales: Vec<EuSale>,
    /// Last day to file, weekends counted.
    pub due: String,
    /// Plain remarks about what is in the numbers and what is not.
    pub notes: Vec<String>,
}

fn whole(d: Decimal) -> Decimal {
    d.round_dp_with_strategy(0, RoundingStrategy::ToZero)
}

/// The tenth of the month after the period, a month later with the standing extension,
/// and Monday if that is a weekend. Public holidays are not known here.
pub fn due(to: Date, extended: bool) -> Date {
    let months = if extended { 2 } else { 1 };
    let d = to
        .first_of_month()
        .saturating_add(months.months())
        .saturating_add(9.days());
    match d.weekday() {
        Weekday::Saturday => d.saturating_add(2.days()),
        Weekday::Sunday => d.saturating_add(1.day()),
        _ => d,
    }
}

/// Order on the form, and what each row is called there in English.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Slot {
    Full,
    Reduced,
    Zero,
    Other,
    EuGoods,
    Export,
    Exempt,
    BuyFull,
    BuyReduced,
    BuyOther,
    BuyEuService,
    BuyForeign,
    ByCustomer,
    EuService,
    Abroad,
    Input,
    InputEuGoods,
    InputImport,
    InputSelf,
}

impl Slot {
    /// Net box, tax box, label.
    fn form(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Full => ("81", "", "Sales at 19 %"),
            Self::Reduced => ("86", "", "Sales at 7 %"),
            Self::Zero => ("87", "", "Sales at 0 %"),
            Self::Other => ("35", "36", "Sales at other rates"),
            Self::EuGoods => ("41", "", "Goods to businesses in other EU countries"),
            Self::Export => ("43", "", "Exports and other exempt sales with deduction"),
            Self::Exempt => ("48", "", "Exempt sales without deduction"),
            Self::BuyFull => ("89", "", "Goods bought in other EU countries, 19 %"),
            Self::BuyReduced => ("93", "", "Goods bought in other EU countries, 7 %"),
            Self::BuyOther => (
                "95",
                "98",
                "Goods bought in other EU countries, other rates",
            ),
            Self::BuyEuService => (
                "46",
                "47",
                "Services bought from EU businesses, you owe the VAT",
            ),
            Self::BuyForeign => ("84", "85", "Other services where you owe the VAT"),
            Self::ByCustomer => (
                "60",
                "",
                "Sales where your customer in Germany owes the VAT",
            ),
            Self::EuService => ("21", "", "Services to businesses in other EU countries"),
            Self::Abroad => ("45", "", "Other sales not taxable in Germany"),
            Self::Input => ("", "66", "VAT on invoices you received"),
            Self::InputEuGoods => ("", "61", "VAT on goods from other EU countries"),
            Self::InputImport => ("", "62", "Import VAT"),
            Self::InputSelf => ("", "67", "VAT you owed yourself on services"),
        }
    }
    /// Boxes whose tax the form works out from the whole-euro base.
    fn rate(self) -> Option<Decimal> {
        match self {
            Self::Full | Self::BuyFull => Some(Decimal::from(19)),
            Self::Reduced | Self::BuyReduced => Some(Decimal::from(7)),
            _ => None,
        }
    }
    fn deduct(self) -> bool {
        self >= Self::Input
    }
    fn taxed(self) -> bool {
        matches!(
            self,
            Self::Full
                | Self::Reduced
                | Self::Other
                | Self::BuyFull
                | Self::BuyReduced
                | Self::BuyOther
                | Self::BuyEuService
                | Self::BuyForeign
        )
    }
}

fn sale(b: &Booked, c: VatCategory, rate: Decimal) -> Option<Slot> {
    if b.doc.treatment == Treatment::SmallBusiness {
        return None;
    }
    let country = b.doc.buyer.address.country.as_str();
    let home = country == "DE" || country.is_empty();
    Some(match c {
        VatCategory::S if rate == Decimal::from(19) => Slot::Full,
        VatCategory::S if rate == Decimal::from(7) => Slot::Reduced,
        VatCategory::S => Slot::Other,
        VatCategory::Z => Slot::Zero,
        VatCategory::E => Slot::Exempt,
        VatCategory::K => Slot::EuGoods,
        VatCategory::G => Slot::Export,
        VatCategory::AE if home => Slot::ByCustomer,
        VatCategory::AE if EU.contains(&country) => Slot::EuService,
        VatCategory::AE | VatCategory::O => Slot::Abroad,
    })
}

pub fn sheet(
    docs: &[Booked],
    expenses: &[Expense],
    from: Date,
    to: Date,
    basis: Basis,
    extended: bool,
) -> VatSheet {
    let mut slots: BTreeMap<Slot, Vec<Proof>> = BTreeMap::new();
    let mut eu: BTreeMap<(String, bool), (String, Decimal)> = BTreeMap::new();
    let mut notes = vec![];
    let mut small = 0;
    let mut nameless = vec![];
    for b in docs {
        let mut mine: Vec<(Slot, Decimal, Decimal, Date)> = vec![];
        for m in moves(b, basis)
            .into_iter()
            .filter(|m| m.date >= from && m.date <= to)
        {
            let Some(slot) = sale(b, m.category, m.rate) else {
                small += 1;
                continue;
            };
            match mine.iter_mut().find(|x| x.0 == slot) {
                Some(x) => {
                    x.1 += m.taxable;
                    x.2 += m.tax;
                }
                None => mine.push((slot, m.taxable, m.tax, m.date)),
            }
        }
        for (slot, base, tax, date) in mine {
            if matches!(slot, Slot::EuGoods | Slot::EuService) {
                let id = super::bank::fold(&b.doc.buyer.vat_id);
                if id.is_empty() {
                    nameless.push(b.doc.number.clone());
                }
                let e = eu
                    .entry((id, slot == Slot::EuGoods))
                    .or_insert_with(|| (b.doc.buyer.name.clone(), Decimal::ZERO));
                e.1 += base;
            }
            slots.entry(slot).or_default().push(Proof {
                id: b.id.clone(),
                expense: false,
                number: b.doc.number.clone(),
                party: b.doc.buyer.name.clone(),
                date: date.to_string(),
                base: Dec(base),
                tax: Dec(tax),
            });
        }
    }
    let mut free = 0;
    for e in expenses {
        let Ok(date) = e.date.parse::<Date>() else {
            continue;
        };
        if date < from || date > to {
            continue;
        }
        let mut add = |slot: Slot, base: Decimal, tax: Decimal| {
            slots.entry(slot).or_default().push(Proof {
                id: e.id.clone(),
                expense: true,
                number: e.reference.clone(),
                party: e.supplier.clone(),
                date: e.date.clone(),
                base: Dec(base),
                tax: Dec(tax),
            });
        };
        let own = percent_of(e.net.0, e.vat_rate.0);
        match e.purchase {
            Purchase::Normal if e.vat.0.is_zero() => free += 1,
            Purchase::Normal => add(Slot::Input, e.net.0, e.vat.0),
            Purchase::Import => add(Slot::InputImport, e.net.0, e.vat.0),
            Purchase::EuGoods => {
                let slot = match e.vat_rate.0 {
                    r if r == Decimal::from(19) => Slot::BuyFull,
                    r if r == Decimal::from(7) => Slot::BuyReduced,
                    _ => Slot::BuyOther,
                };
                add(slot, e.net.0, own);
                add(Slot::InputEuGoods, e.net.0, own);
            }
            Purchase::EuService => {
                add(Slot::BuyEuService, e.net.0, own);
                add(Slot::InputSelf, e.net.0, own);
            }
            Purchase::ForeignService => {
                add(Slot::BuyForeign, e.net.0, own);
                add(Slot::InputSelf, e.net.0, own);
            }
        }
    }
    let (mut payable, mut exact) = (Decimal::ZERO, Decimal::ZERO);
    let boxes: Vec<VatBox> = slots
        .into_iter()
        .map(|(slot, proofs)| {
            let (base_box, tax_box, label) = slot.form();
            let base: Decimal = proofs.iter().map(|p| p.base.0).sum();
            let sum: Decimal = proofs.iter().map(|p| p.tax.0).sum();
            let shown = whole(base);
            let tax = match slot.rate() {
                Some(r) => percent_of(shown, r),
                None => round2(sum),
            };
            if slot.deduct() {
                payable -= tax;
                exact -= sum;
            } else if slot.taxed() {
                payable += tax;
                exact += sum;
            }
            VatBox {
                base_box: base_box.into(),
                tax_box: tax_box.into(),
                label: label.into(),
                base: (!base_box.is_empty()).then_some(Dec(shown)),
                tax: (slot.taxed() || slot.deduct()).then_some(Dec(tax)),
                deduct: slot.deduct(),
                proofs,
            }
        })
        .collect();
    if small > 0 {
        notes.push("Invoices without VAT under the small business rule are not in these boxes. Small businesses usually file no advance return.".into());
    }
    if !nameless.is_empty() {
        notes.push(format!(
            "The EU sales list needs the client's VAT ID. It is missing on {}.",
            nameless.join(", ")
        ));
    }
    if free > 0 {
        notes.push(format!(
            "{free} {} no VAT and {} in no box.",
            if free == 1 {
                "expense carries"
            } else {
                "expenses carry"
            },
            if free == 1 { "is" } else { "are" }
        ));
    }
    if docs.iter().any(|b| {
        b.doc.kind == DocKind::Invoice
            && !b.doc.buyer.address.country.is_empty()
            && b.doc.currency != b.doc.home_currency
            && b.doc
                .issue_date
                .parse::<Date>()
                .is_ok_and(|d| d >= from && d <= to)
    }) {
        notes.push("Invoices in other currencies are counted at the rate printed on them.".into());
    }
    VatSheet {
        from: from.to_string(),
        to: to.to_string(),
        boxes,
        payable: Dec(round2(payable)),
        exact: Dec(round2(exact)),
        eu_sales: eu
            .into_iter()
            .map(|((vat_id, goods), (client, a))| EuSale {
                vat_id,
                client,
                goods,
                amount: Dec(whole(a)),
            })
            .collect(),
        due: due(to, extended).to_string(),
        notes,
    }
}

/// What was filed for a period, kept so that later changes show.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Filed {
    /// `2026-11` or `2026-Q4`.
    pub id: String,
    pub at: String,
    pub payable: Dec,
    /// Box number and value, as typed into the form.
    pub values: Vec<(String, Dec)>,
}

/// Box numbers and the values to type in.
pub fn values(s: &VatSheet) -> Vec<(String, Dec)> {
    let mut v = vec![];
    for b in &s.boxes {
        if let (false, Some(x)) = (b.base_box.is_empty(), b.base) {
            v.push((b.base_box.clone(), x));
        }
        if let (false, Some(x)) = (b.tax_box.is_empty(), b.tax) {
            v.push((b.tax_box.clone(), x));
        }
    }
    v.push(("83".into(), s.payable));
    v
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub code: String,
    pub filed: Dec,
    pub now: Dec,
}

/// Boxes that no longer hold what was filed.
pub fn changes(filed: &Filed, now: &VatSheet) -> Vec<Change> {
    let now = values(now);
    let get =
        |v: &[(String, Dec)], c: &str| v.iter().find(|x| x.0 == c).map_or(Dec::default(), |x| x.1);
    let mut codes: Vec<&String> = now.iter().chain(&filed.values).map(|x| &x.0).collect();
    codes.sort();
    codes.dedup();
    codes
        .into_iter()
        .filter_map(|c| {
            let (a, b) = (get(&filed.values, c), get(&now, c));
            (a.0 != b.0).then(|| Change {
                code: c.clone(),
                filed: a,
                now: b,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::doc::tests::{d, line};
    use super::super::doc::{Address, Document, Party};
    use super::*;
    use jiff::civil::date;

    fn doc(no: &str, on: &str, country: &str, t: Treatment, lines: &[(&str, &str)]) -> Booked {
        Booked {
            id: no.into(),
            doc: Document {
                number: no.into(),
                issue_date: on.into(),
                treatment: t,
                buyer: Party {
                    name: format!("Client {country}"),
                    vat_id: if country == "DE" { "" } else { "FR00999000001" }.into(),
                    address: Address {
                        country: country.into(),
                        ..Address::default()
                    },
                    ..Party::default()
                },
                lines: lines.iter().map(|(p, r)| line("1", p, r)).collect(),
                ..Document::default()
            },
            payments: vec![],
        }
    }
    fn cost(net: &str, rate: &str, vat: &str, purchase: Purchase) -> Expense {
        Expense {
            id: net.into(),
            date: "2026-11-05".into(),
            supplier: "S".into(),
            net: d(net),
            vat_rate: d(rate),
            vat: d(vat),
            purchase,
            ..Expense::default()
        }
    }
    fn get(s: &VatSheet, code: &str) -> Option<String> {
        values(s)
            .into_iter()
            .find(|x| x.0 == code)
            .map(|x| x.1.0.to_string())
    }
    fn month(docs: &[Booked], ex: &[Expense]) -> VatSheet {
        sheet(
            docs,
            ex,
            date(2026, 11, 1),
            date(2026, 11, 30),
            Basis::Issued,
            false,
        )
    }

    #[test]
    fn every_kind_of_sale_lands_in_its_box() {
        let s = month(
            &[
                doc(
                    "1",
                    "2026-11-02",
                    "DE",
                    Treatment::Domestic,
                    &[("1000.99", "19"), ("50.50", "7")],
                ),
                doc(
                    "2",
                    "2026-11-03",
                    "FR",
                    Treatment::ReverseCharge,
                    &[("300", "0")],
                ),
                doc("3", "2026-11-03", "FR", Treatment::IntraEu, &[("400", "0")]),
                doc("4", "2026-11-03", "CH", Treatment::Export, &[("500", "0")]),
                doc(
                    "5",
                    "2026-11-03",
                    "DE",
                    Treatment::ReverseCharge,
                    &[("600", "0")],
                ),
                doc(
                    "6",
                    "2026-11-03",
                    "CH",
                    Treatment::OutsideScope,
                    &[("700", "0")],
                ),
                doc("7", "2026-11-03", "DE", Treatment::Exempt, &[("800", "0")]),
                doc(
                    "8",
                    "2026-10-31",
                    "DE",
                    Treatment::Domestic,
                    &[("9000", "19")],
                ),
            ],
            &[],
        );
        for (code, want) in [
            ("81", "1000"),
            ("86", "50"),
            ("21", "300"),
            ("41", "400"),
            ("43", "500"),
            ("60", "600"),
            ("45", "700"),
            ("48", "800"),
            ("83", "193.50"),
        ] {
            assert_eq!(get(&s, code).as_deref(), Some(want), "box {code}");
        }
        assert_eq!(s.exact.0.to_string(), "193.73");
        assert_eq!(s.eu_sales.len(), 2);
    }

    #[test]
    fn tax_owed_on_purchases_goes_in_and_out() {
        let s = month(
            &[],
            &[
                cost("100", "19", "19.00", Purchase::Normal),
                cost("59.90", "19", "0", Purchase::EuService),
                cost("20", "19", "0", Purchase::ForeignService),
                cost("1000", "19", "0", Purchase::EuGoods),
                cost("30", "0", "0", Purchase::Normal),
            ],
        );
        for (code, want) in [
            ("66", "19.00"),
            ("46", "59"),
            ("47", "11.38"),
            ("84", "20"),
            ("85", "3.80"),
            ("89", "1000"),
            ("61", "190.00"),
            ("67", "15.18"),
            ("83", "-19.00"),
        ] {
            assert_eq!(get(&s, code).as_deref(), Some(want), "box {code}");
        }
        assert!(s.notes.iter().any(|n| n.starts_with("1 expense carries")));
    }

    #[test]
    fn what_changes_after_filing_shows() {
        let docs = [doc(
            "1",
            "2026-11-02",
            "DE",
            Treatment::Domestic,
            &[("1000", "19")],
        )];
        let before = month(&docs, &[]);
        let filed = Filed {
            id: "2026-11".into(),
            values: values(&before),
            payable: before.payable,
            ..Filed::default()
        };
        assert!(changes(&filed, &before).is_empty());
        let after = month(&docs, &[cost("100", "19", "19.00", Purchase::Normal)]);
        let c = changes(&filed, &after);
        assert_eq!(
            c.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(),
            ["66", "83"]
        );
    }

    #[test]
    fn the_deadline_moves_off_weekends() {
        assert_eq!(due(date(2026, 11, 30), false), date(2026, 12, 10));
        assert_eq!(due(date(2026, 12, 31), false), date(2027, 1, 11));
        assert_eq!(due(date(2026, 12, 31), true), date(2027, 2, 10));
    }
}
