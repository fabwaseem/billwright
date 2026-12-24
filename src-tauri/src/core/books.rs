// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Revenue and VAT summaries, and the files an accountant asks for.

use super::doc::{DocKind, Document, VatCategory, home_groups, totals};
use super::money::{Dec, plain, round2};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    #[default]
    Transfer,
    Card,
    Cash,
    Other,
    /// Early payment discount the client took. Lowers revenue and VAT.
    Discount,
    /// Given up as uncollectable. Closes the invoice; VAT is left for the accountant.
    WriteOff,
}

impl Method {
    pub fn is_money(self) -> bool {
        !matches!(self, Self::Discount | Self::WriteOff)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Transfer => "transfer",
            Self::Card => "card",
            Self::Cash => "cash",
            Self::Other => "other",
            Self::Discount => "discount",
            Self::WriteOff => "writeOff",
        }
    }
    pub fn parse(s: &str) -> Self {
        [
            Self::Card,
            Self::Cash,
            Self::Other,
            Self::Discount,
            Self::WriteOff,
        ]
        .into_iter()
        .find(|m| m.as_str() == s)
        .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Payment {
    pub id: String,
    pub document_id: String,
    pub date: String,
    /// In the document's currency, always positive. On a credit note it is a refund.
    pub amount: Dec,
    pub method: Method,
    pub note: String,
}

/// Who owes the VAT on something bought. Decides the boxes of the return.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Purchase {
    /// VAT is on the invoice, or there is none.
    #[default]
    Normal,
    /// A service from a business in another EU country, without VAT on the invoice.
    EuService,
    /// Goods from another EU country, without VAT on the invoice.
    EuGoods,
    /// Another service where the customer owes the VAT, such as one from outside the EU.
    ForeignService,
    /// Import VAT paid at the border.
    Import,
}

impl Purchase {
    /// The buyer works out the VAT on the net amount, and usually deducts it again.
    pub fn self_assessed(self) -> bool {
        matches!(self, Self::EuService | Self::EuGoods | Self::ForeignService)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Expense {
    pub id: String,
    pub date: String,
    pub supplier: String,
    pub reference: String,
    pub category: String,
    pub description: String,
    /// In the home currency.
    pub net: Dec,
    pub vat_rate: Dec,
    pub vat: Dec,
    /// Stored file, if a receipt was attached.
    pub receipt: String,
    pub receipt_name: String,
    pub received_id: String,
    pub purchase: Purchase,
}

/// An issued tax document with everything booked on it.
#[derive(Clone, Debug)]
pub struct Booked {
    pub id: String,
    pub doc: Document,
    pub payments: Vec<Payment>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Basis {
    /// VAT falls due when the invoice is issued.
    #[default]
    Issued,
    /// VAT falls due when the money arrives.
    Paid,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Month {
    pub month: String,
    pub net: Dec,
    pub vat: Dec,
    pub expenses: Dec,
    pub input_vat: Dec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VatRow {
    pub category: VatCategory,
    pub rate: Dec,
    pub taxable: Dec,
    pub tax: Dec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub name: String,
    pub amount: Dec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub months: Vec<Month>,
    pub vat: Vec<VatRow>,
    pub clients: Vec<Named>,
    pub categories: Vec<Named>,
    pub net: Dec,
    pub output_vat: Dec,
    pub expenses: Dec,
    pub input_vat: Dec,
    /// Output VAT less input VAT.
    pub vat_due: Dec,
    pub documents: u32,
}

/// One dated movement in one VAT group, in the home currency.
pub(super) struct Move {
    pub date: Date,
    pub category: VatCategory,
    pub rate: Decimal,
    pub taxable: Decimal,
    pub tax: Decimal,
}

/// The part of every VAT group that `from..to` of the gross stands for. Taking the
/// difference of two running shares means full payment adds up to the cent.
fn slice(b: &Booked, date: Date, from: Decimal, to: Decimal, sign: Decimal) -> Vec<Move> {
    let t = totals(&b.doc);
    if t.gross.0.is_zero() {
        return vec![];
    }
    let part = |x: Decimal| round2(x * to / t.gross.0) - round2(x * from / t.gross.0);
    home_groups(&b.doc, &t)
        .into_iter()
        .map(|(category, rate, taxable, tax)| Move {
            date,
            category,
            rate,
            taxable: sign * part(taxable),
            tax: sign * part(tax),
        })
        .collect()
}

pub(super) fn moves(b: &Booked, basis: Basis) -> Vec<Move> {
    let sign = b.doc.kind.sign();
    let gross = totals(&b.doc).gross.0;
    let mut out = vec![];
    if basis == Basis::Issued
        && let Ok(date) = b.doc.issue_date.parse()
    {
        out.extend(slice(b, date, Decimal::ZERO, gross, sign));
    }
    let mut run = Decimal::ZERO;
    for p in &b.payments {
        let Ok(date) = p.date.parse() else { continue };
        let next = run + p.amount.0;
        match (basis, p.method) {
            (Basis::Issued, Method::Discount) => out.extend(slice(b, date, run, next, -sign)),
            (Basis::Paid, m) if m.is_money() => out.extend(slice(b, date, run, next, sign)),
            _ => {}
        }
        run = next;
    }
    out
}

pub fn summary(
    docs: &[Booked],
    expenses: &[Expense],
    from: Date,
    to: Date,
    basis: Basis,
) -> Summary {
    let mut months: BTreeMap<String, Month> = BTreeMap::new();
    let mut m = from.first_of_month();
    while m <= to && months.len() < 240 {
        let key = m.strftime("%Y-%m").to_string();
        months.insert(
            key.clone(),
            Month {
                month: key,
                ..Month::default()
            },
        );
        let Ok(next) = m.last_of_month().tomorrow() else {
            break;
        };
        m = next;
    }
    let mut vat: Vec<VatRow> = vec![];
    let mut clients: BTreeMap<String, Decimal> = BTreeMap::new();
    let mut categories: BTreeMap<String, Decimal> = BTreeMap::new();
    let mut documents = 0;
    let (mut spent, mut input) = (Decimal::ZERO, Decimal::ZERO);
    for b in docs {
        let mut any = false;
        for mv in moves(b, basis)
            .into_iter()
            .filter(|m| m.date >= from && m.date <= to)
        {
            any = true;
            if let Some(m) = months.get_mut(&mv.date.strftime("%Y-%m").to_string()) {
                m.net.0 += mv.taxable;
                m.vat.0 += mv.tax;
            }
            *clients
                .entry(b.doc.buyer.name.trim().to_string())
                .or_default() += mv.taxable;
            match vat
                .iter_mut()
                .find(|r| r.category == mv.category && r.rate.0 == mv.rate)
            {
                Some(r) => {
                    r.taxable.0 += mv.taxable;
                    r.tax.0 += mv.tax;
                }
                None => vat.push(VatRow {
                    category: mv.category,
                    rate: Dec(mv.rate),
                    taxable: Dec(mv.taxable),
                    tax: Dec(mv.tax),
                }),
            }
        }
        documents += u32::from(any);
    }
    for e in expenses {
        let Ok(date) = e.date.parse::<Date>() else {
            continue;
        };
        if date < from || date > to {
            continue;
        }
        if let Some(m) = months.get_mut(&date.strftime("%Y-%m").to_string()) {
            m.expenses.0 += e.net.0;
            m.input_vat.0 += e.vat.0;
        }
        spent += e.net.0;
        input += e.vat.0;
        *categories.entry(e.category.trim().to_string()).or_default() += e.net.0;
    }
    vat.sort_by(|a, b| b.rate.cmp(&a.rate).then(a.category.cmp(&b.category)));
    let named = |m: BTreeMap<String, Decimal>| {
        let mut v: Vec<Named> = m
            .into_iter()
            .map(|(name, a)| Named {
                name,
                amount: Dec(a),
            })
            .collect();
        v.sort_by(|a, b| b.amount.cmp(&a.amount).then(a.name.cmp(&b.name)));
        v
    };
    let months: Vec<Month> = months.into_values().collect();
    let net = round2(vat.iter().map(|r| r.taxable.0).sum());
    let output = round2(vat.iter().map(|r| r.tax.0).sum());
    let (exp, input) = (round2(spent), round2(input));
    Summary {
        months,
        vat,
        clients: named(clients),
        categories: named(categories),
        net: Dec(net),
        output_vat: Dec(output),
        expenses: Dec(exp),
        input_vat: Dec(input),
        vat_due: Dec(round2(output - input)),
        documents,
    }
}

/// What the accountant's program calls things.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Datev {
    pub consultant: String,
    pub client: String,
    pub debtors: String,
    pub creditors: String,
    pub bank: String,
    pub revenue19: String,
    pub revenue7: String,
    pub revenue_other: String,
    pub small_business: String,
    pub reverse_charge: String,
    pub intra_eu: String,
    pub export: String,
    pub exempt: String,
    pub expense: String,
}

impl Datev {
    pub fn skr03() -> Self {
        let s = |x: &str| x.to_string();
        Self {
            consultant: s("1001"),
            client: s("1"),
            debtors: s("10000"),
            creditors: s("70000"),
            bank: s("1200"),
            revenue19: s("8400"),
            revenue7: s("8300"),
            revenue_other: s("8200"),
            small_business: s("8195"),
            reverse_charge: s("8337"),
            intra_eu: s("8125"),
            export: s("8120"),
            exempt: s("8100"),
            expense: s("4900"),
        }
    }
    fn account(&self, d: &Document, c: VatCategory, rate: Decimal) -> &str {
        use super::doc::Treatment;
        match (c, d.treatment) {
            (_, Treatment::SmallBusiness) => &self.small_business,
            (VatCategory::AE, _) => &self.reverse_charge,
            (VatCategory::K, _) => &self.intra_eu,
            (VatCategory::G, _) => &self.export,
            (VatCategory::E, _) => &self.exempt,
            (VatCategory::S, _) if rate == Decimal::from(19) => &self.revenue19,
            (VatCategory::S, _) if rate == Decimal::from(7) => &self.revenue7,
            _ => &self.revenue_other,
        }
    }
}

impl Default for Datev {
    fn default() -> Self {
        Self::skr03()
    }
}

fn comma(d: Decimal) -> String {
    round2(d.abs()).to_string().replace('.', ",")
}

fn quoted(s: &str, max: usize) -> String {
    let t: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect();
    format!("\"{}\"", t.replace('"', "\"\""))
}

/// A booking batch in the layout of DATEV's EXTF format (version 700, category 21), as
/// Windows-1252 bytes. Written from the published layout; not checked by DATEV software.
pub fn datev(
    docs: &[Booked],
    expenses: &[Expense],
    from: Date,
    to: Date,
    a: &Datev,
    stamp: &str,
) -> Result<Vec<u8>, String> {
    if from.year() != to.year() {
        return Err(
            "A DATEV batch covers one financial year. Choose a period inside one year.".into(),
        );
    }
    let digits = |s: &str| !s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit());
    let all = [
        &a.consultant,
        &a.client,
        &a.debtors,
        &a.creditors,
        &a.bank,
        &a.revenue19,
        &a.revenue7,
        &a.revenue_other,
        &a.small_business,
        &a.reverse_charge,
        &a.intra_eu,
        &a.export,
        &a.exempt,
        &a.expense,
    ];
    if !all.into_iter().all(|s| digits(s)) {
        return Err("Every DATEV number and account must be digits only. Check them in Settings, Accountant.".into());
    }
    let day = |d: Date| d.strftime("%Y%m%d").to_string();
    let mut out = format!(
        "\"EXTF\";700;21;\"Buchungsstapel\";13;{stamp};;\"BW\";\"\";\"\";{};{};{}0101;{};{};{};\"Billwright\";\"\";1;0;0;\"EUR\";;\"\";;;\"\";;;\"\";\"\"\r\n",
        a.consultant,
        a.client,
        from.year(),
        a.revenue19.len(),
        day(from),
        day(to),
    );
    out.push_str("Umsatz (ohne Soll/Haben-Kz);Soll/Haben-Kennzeichen;WKZ Umsatz;Kurs;Basis-Umsatz;WKZ Basis-Umsatz;Konto;Gegenkonto (ohne BU-Schlüssel);BU-Schlüssel;Belegdatum;Belegfeld 1;Belegfeld 2;Skonto;Buchungstext\r\n");
    let mut row = |amount: Decimal,
                   debit: bool,
                   account: &str,
                   contra: &str,
                   key: &str,
                   date: Date,
                   no: &str,
                   text: &str| {
        if amount.is_zero() {
            return;
        }
        let debit = debit == (amount > Decimal::ZERO);
        // Belegfeld 1 allows a narrow set of characters.
        let no: String = no
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || "$&%*+-/".contains(*c))
            .collect();
        out.push_str(&format!(
            "{};\"{}\";\"EUR\";;;\"\";{account};{contra};{};{};{};\"\";;{}\r\n",
            comma(amount),
            if debit { "S" } else { "H" },
            quoted(key, 4),
            date.strftime("%d%m"),
            quoted(&no, 36),
            quoted(text, 60),
        ));
    };
    let within = |s: &str| s.parse::<Date>().ok().filter(|d| *d >= from && *d <= to);
    for b in docs {
        let sign = b.doc.kind.sign();
        let t = totals(&b.doc);
        if let Some(date) = within(&b.doc.issue_date) {
            for (c, rate, taxable, tax) in home_groups(&b.doc, &t) {
                row(
                    sign * (taxable + tax),
                    true,
                    &a.debtors,
                    a.account(&b.doc, c, rate),
                    "",
                    date,
                    &b.doc.number,
                    &b.doc.buyer.name,
                );
            }
        }
        let fx = if t.gross.0.is_zero() {
            Decimal::ONE
        } else {
            t.home_gross.0 / t.gross.0
        };
        for p in b.payments.iter().filter(|p| p.method.is_money()) {
            if let Some(date) = within(&p.date) {
                row(
                    sign * round2(p.amount.0 * fx),
                    true,
                    &a.bank,
                    &a.debtors,
                    "",
                    date,
                    &b.doc.number,
                    &b.doc.buyer.name,
                );
            }
        }
    }
    for e in expenses {
        if let Some(date) = within(&e.date) {
            let key = match plain(e.vat_rate.0).as_str() {
                "19" if !e.vat.0.is_zero() => "9",
                "7" if !e.vat.0.is_zero() => "8",
                _ => "",
            };
            row(
                e.net.0 + e.vat.0,
                true,
                &a.expense,
                &a.creditors,
                key,
                date,
                &e.reference,
                &e.supplier,
            );
        }
    }
    Ok(encoding_rs::WINDOWS_1252.encode(&out).0.into_owned())
}

/// Spreadsheets differ: continental ones want `;` and a decimal comma.
#[derive(Clone, Copy)]
pub struct Csv {
    pub continental: bool,
}

impl Csv {
    pub fn num(self, d: Decimal) -> String {
        let s = round2(d).to_string();
        if self.continental {
            s.replace('.', ",")
        } else {
            s
        }
    }
    pub fn write(self, rows: Vec<Vec<String>>) -> Result<Vec<u8>, String> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(if self.continental { b';' } else { b',' })
            .terminator(csv::Terminator::CRLF)
            .from_writer(b"\xEF\xBB\xBF".to_vec());
        for r in rows {
            w.write_record(&r)
                .map_err(|_| "The CSV file could not be written.".to_string())?;
        }
        w.into_inner()
            .map_err(|_| "The CSV file could not be written.".into())
    }
}

/// A cell that a spreadsheet will not run as a formula.
pub fn safe(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.into()
    }
}

pub fn header(h: &[&str]) -> Vec<String> {
    h.iter().map(|s| (*s).to_string()).collect()
}

pub fn documents_csv(docs: &[Booked], c: Csv) -> Result<Vec<u8>, String> {
    let mut rows = vec![header(&[
        "Number",
        "Type",
        "Issue date",
        "Due date",
        "Client",
        "Client VAT ID",
        "VAT category",
        "VAT rate",
        "Net",
        "VAT",
        "Gross",
        "Home currency",
        "Document currency",
        "Exchange rate",
    ])];
    for b in docs {
        let d = &b.doc;
        let s = d.kind.sign();
        for (cat, rate, net, tax) in home_groups(d, &totals(d)) {
            rows.push(vec![
                safe(&d.number),
                match d.kind {
                    DocKind::CreditNote => "Credit note",
                    DocKind::Deposit => "Deposit invoice",
                    _ => "Invoice",
                }
                .into(),
                d.issue_date.clone(),
                d.due_date.clone(),
                safe(&d.buyer.name),
                safe(&d.buyer.vat_id),
                cat.code().into(),
                c.num(rate),
                c.num(s * net),
                c.num(s * tax),
                c.num(s * (net + tax)),
                d.home_currency.clone(),
                d.currency.clone(),
                if d.currency == d.home_currency {
                    String::new()
                } else {
                    plain(d.fx_rate.0)
                },
            ]);
        }
    }
    c.write(rows)
}

pub fn payments_csv(docs: &[Booked], c: Csv) -> Result<Vec<u8>, String> {
    let mut rows = vec![header(&[
        "Date", "Document", "Client", "Amount", "Currency", "Method", "Note",
    ])];
    let mut all: Vec<(&Booked, &Payment)> = docs
        .iter()
        .flat_map(|b| b.payments.iter().map(move |p| (b, p)))
        .collect();
    all.sort_by(|a, b| a.1.date.cmp(&b.1.date));
    for (b, p) in all {
        rows.push(vec![
            p.date.clone(),
            safe(&b.doc.number),
            safe(&b.doc.buyer.name),
            c.num(b.doc.kind.sign() * p.amount.0),
            b.doc.currency.clone(),
            p.method.as_str().into(),
            safe(&p.note),
        ]);
    }
    c.write(rows)
}

pub fn expenses_csv(list: &[Expense], currency: &str, c: Csv) -> Result<Vec<u8>, String> {
    let mut rows = vec![header(&[
        "Date",
        "Supplier",
        "Reference",
        "Category",
        "Description",
        "Net",
        "VAT rate",
        "VAT",
        "Gross",
        "Currency",
        "Receipt",
    ])];
    for e in list {
        rows.push(vec![
            e.date.clone(),
            safe(&e.supplier),
            safe(&e.reference),
            safe(&e.category),
            safe(&e.description),
            c.num(e.net.0),
            c.num(e.vat_rate.0),
            c.num(e.vat.0),
            c.num(e.net.0 + e.vat.0),
            currency.into(),
            safe(&e.receipt_name),
        ]);
    }
    c.write(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::doc::Treatment;
    use crate::core::doc::tests::{d, line};
    use jiff::civil::date;

    fn inv(no: &str, on: &str, kind: DocKind) -> Document {
        let mut x = Document {
            kind,
            number: no.into(),
            issue_date: on.into(),
            lines: vec![line("1", "100", "19"), line("1", "50", "7")],
            ..Document::default()
        };
        x.buyer.name = "Käfer & Söhne".into();
        x
    }
    fn pay(on: &str, a: &str, method: Method) -> Payment {
        Payment {
            date: on.into(),
            amount: d(a),
            method,
            ..Payment::default()
        }
    }
    fn year() -> (Date, Date) {
        (date(2026, 1, 1), date(2026, 12, 31))
    }

    #[test]
    fn issued_basis_nets_credit_notes() {
        let docs = [
            Booked {
                id: String::new(),
                doc: inv("1", "2026-03-31", DocKind::Invoice),
                payments: vec![],
            },
            Booked {
                id: String::new(),
                doc: inv("2", "2026-04-01", DocKind::CreditNote),
                payments: vec![],
            },
            Booked {
                id: String::new(),
                doc: inv("3", "2025-12-31", DocKind::Invoice),
                payments: vec![],
            },
        ];
        let s = summary(&docs, &[], year().0, year().1, Basis::Issued);
        assert_eq!((s.net, s.output_vat), (d("0.00"), d("0.00")));
        assert_eq!(s.months.len(), 12);
        assert_eq!(s.months[2].net, d("150.00"));
        assert_eq!(s.months[3].vat, d("-22.50"));
        assert_eq!(s.documents, 2);
    }

    #[test]
    fn paid_basis_counts_money_and_adds_up_after_part_payments() {
        // Gross is 172.50; three awkward parts.
        let b = Booked {
            id: String::new(),
            doc: inv("1", "2026-01-10", DocKind::Invoice),
            payments: vec![
                pay("2026-02-01", "33.33", Method::Transfer),
                pay("2026-03-01", "100.01", Method::Cash),
                pay("2027-01-02", "39.16", Method::Transfer),
            ],
        };
        let s = summary(
            std::slice::from_ref(&b),
            &[],
            year().0,
            year().1,
            Basis::Paid,
        );
        assert_eq!(s.months[0].net, Dec::default());
        let off = s.net.0 + s.output_vat.0 - d("133.34").0;
        assert!(
            off.abs() <= Decimal::new(2, 2),
            "each group rounds on its own: {off}"
        );
        let all = summary(&[b], &[], date(2026, 1, 1), date(2027, 12, 31), Basis::Paid);
        assert_eq!((all.net, all.output_vat), (d("150.00"), d("22.50")));
    }

    #[test]
    fn a_taken_discount_lowers_revenue_and_vat_on_its_day() {
        let b = Booked {
            id: String::new(),
            doc: inv("1", "2026-01-10", DocKind::Invoice),
            payments: vec![
                pay("2026-02-01", "169.05", Method::Transfer),
                pay("2026-02-01", "3.45", Method::Discount),
            ],
        };
        let s = summary(&[b], &[], year().0, year().1, Basis::Issued);
        assert_eq!(s.months[1].net, d("-3.00"));
        assert_eq!(s.months[1].vat, d("-0.45"));
        assert_eq!(s.net, d("147.00"));
    }

    #[test]
    fn a_write_off_leaves_revenue_alone() {
        let b = Booked {
            id: String::new(),
            doc: inv("1", "2026-01-10", DocKind::Invoice),
            payments: vec![pay("2026-02-01", "172.50", Method::WriteOff)],
        };
        assert_eq!(
            summary(
                std::slice::from_ref(&b),
                &[],
                year().0,
                year().1,
                Basis::Issued
            )
            .net,
            d("150.00")
        );
        assert_eq!(
            summary(&[b], &[], year().0, year().1, Basis::Paid).net,
            d("0.00")
        );
    }

    #[test]
    fn expenses_give_input_vat() {
        let e = Expense {
            date: "2026-05-05".into(),
            net: d("100"),
            vat: d("19"),
            ..Expense::default()
        };
        let s = summary(&[], &[e], year().0, year().1, Basis::Issued);
        assert_eq!(
            (s.expenses, s.input_vat, s.vat_due),
            (d("100.00"), d("19.00"), d("-19.00"))
        );
    }

    #[test]
    fn datev_batch() {
        let mut small = inv("RE_3", "2026-06-01", DocKind::Invoice);
        small.treatment = Treatment::SmallBusiness;
        let docs = [
            Booked {
                id: String::new(),
                doc: inv("RE-1", "2026-03-31", DocKind::Invoice),
                payments: vec![pay("2026-04-02", "172.50", Method::Transfer)],
            },
            Booked {
                id: String::new(),
                doc: inv("GS-1", "2026-04-01", DocKind::CreditNote),
                payments: vec![],
            },
            Booked {
                id: String::new(),
                doc: small,
                payments: vec![],
            },
        ];
        let e = Expense {
            date: "2026-05-05".into(),
            supplier: "Papier \"Rau\"".into(),
            net: d("100"),
            vat: d("19"),
            vat_rate: d("19"),
            ..Expense::default()
        };
        let bytes = datev(
            &docs,
            &[e],
            year().0,
            year().1,
            &Datev::default(),
            "20261224101500000",
        )
        .unwrap();
        let text = encoding_rs::WINDOWS_1252.decode(&bytes).0.into_owned();
        assert!(bytes.windows(5).any(|w| w == b"K\xE4fer"), "cp1252 umlaut");
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(rows[0].split(';').count(), 31);
        assert!(rows[0].starts_with("\"EXTF\";700;21;\"Buchungsstapel\";13;20261224101500000;"));
        assert_eq!(rows[1].split(';').count(), 14);
        assert_eq!(
            rows[2],
            "119,00;\"S\";\"EUR\";;;\"\";10000;8400;\"\";3103;\"RE-1\";\"\";;\"Käfer & Söhne\""
        );
        assert!(rows[3].starts_with("53,50;\"S\";\"EUR\";;;\"\";10000;8300;"));
        assert!(rows[4].starts_with("172,50;\"S\";\"EUR\";;;\"\";1200;10000;\"\";0204;"));
        assert!(
            rows[5].starts_with("119,00;\"H\""),
            "credit note is on the other side"
        );
        assert!(rows[7].contains(";8195;") && rows[7].contains("\"RE3\""));
        assert!(
            rows[8].contains(";4900;70000;\"9\";0505;") && rows[8].contains("Papier \"\"Rau\"\"")
        );
        assert!(
            datev(
                &docs,
                &[],
                date(2025, 12, 1),
                date(2026, 1, 31),
                &Datev::default(),
                ""
            )
            .is_err()
        );
        let bad = Datev {
            bank: "12;00".into(),
            ..Datev::default()
        };
        assert!(datev(&docs, &[], year().0, year().1, &bad, "").is_err());
    }

    #[test]
    fn csv_is_safe_for_spreadsheets() {
        let mut x = inv("1", "2026-03-31", DocKind::CreditNote);
        x.buyer.name = "=cmd|' /C calc'!A0;x".into();
        let docs = [Booked {
            id: String::new(),
            doc: x,
            payments: vec![],
        }];
        let s =
            String::from_utf8(documents_csv(&docs, Csv { continental: true }).unwrap()).unwrap();
        assert!(s.starts_with('\u{feff}'));
        assert!(s.contains("\"'=cmd|' /C calc'!A0;x\""));
        assert!(s.contains(";-119,00;"));
        let s =
            String::from_utf8(documents_csv(&docs, Csv { continental: false }).unwrap()).unwrap();
        assert!(s.contains(",-119.00,"));
    }
}
