// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The EN 16931 semantic model. Values stay as the text found in the file so the
//! validator can report exactly what is wrong with them.

use serde::{Deserialize, Serialize};
use specta::Type;

pub type Txt = Option<String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "lowercase")]
pub enum Syntax {
    #[default]
    Cii,
    Ubl,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct EInvoice {
    pub syntax: Syntax,
    /// UBL uses a separate root element for credit notes.
    pub credit_note_root: bool,
    pub specification_id: Txt,
    pub business_process: Txt,
    pub number: Txt,
    pub issue_date: Txt,
    pub type_code: Txt,
    pub currency: Txt,
    pub tax_currency: Txt,
    pub tax_point_date: Txt,
    pub tax_point_code: Txt,
    pub due_date: Txt,
    pub buyer_reference: Txt,
    pub project_reference: Txt,
    pub contract_reference: Txt,
    pub order_reference: Txt,
    pub sales_order_reference: Txt,
    pub notes: Vec<Note>,
    pub preceding: Vec<Preceding>,
    pub seller: Option<EParty>,
    pub buyer: Option<EParty>,
    pub payee_name: Txt,
    pub tax_representative: Option<EParty>,
    pub delivery: Option<Delivery>,
    pub period: Option<Period>,
    pub payments: Vec<PaymentMeans>,
    pub remittance: Txt,
    pub terms: Txt,
    pub allowances: Vec<AllowanceCharge>,
    pub totals: Option<ETotals>,
    pub breakdown: Vec<Breakdown>,
    pub lines: Vec<ELine>,
    pub attachments: Vec<Attachment>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub subject: Txt,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct Preceding {
    pub number: Txt,
    pub date: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct EAddress {
    pub line1: Txt,
    pub line2: Txt,
    pub line3: Txt,
    pub city: Txt,
    pub postcode: Txt,
    pub region: Txt,
    pub country: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct Scheme {
    pub value: String,
    pub scheme: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct EParty {
    pub name: Txt,
    pub trading_name: Txt,
    pub ids: Vec<Scheme>,
    pub legal_id: Option<Scheme>,
    pub legal_info: Txt,
    pub vat_id: Txt,
    pub tax_id: Txt,
    pub endpoint: Option<Scheme>,
    pub address: Option<EAddress>,
    pub contact: Option<EContact>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct EContact {
    pub name: Txt,
    pub phone: Txt,
    pub email: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub name: Txt,
    pub date: Txt,
    pub address: Option<EAddress>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub start: Txt,
    pub end: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMeans {
    pub code: Txt,
    pub text: Txt,
    pub iban: Txt,
    pub account_name: Txt,
    pub bic: Txt,
    pub card: Txt,
    pub mandate: Txt,
    pub creditor_id: Txt,
    pub debited_iban: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct AllowanceCharge {
    pub charge: bool,
    pub amount: Txt,
    pub base: Txt,
    pub percent: Txt,
    pub reason: Txt,
    pub reason_code: Txt,
    pub category: Txt,
    pub rate: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct ETotals {
    pub lines: Txt,
    pub allowances: Txt,
    pub charges: Txt,
    pub net: Txt,
    pub tax: Txt,
    /// VAT totals stated in the invoice currency. More than one is ambiguous.
    #[serde(skip)]
    #[specta(skip)]
    pub tax_count: u32,
    pub tax_accounting: Txt,
    pub gross: Txt,
    pub prepaid: Txt,
    pub rounding: Txt,
    pub due: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct Breakdown {
    pub taxable: Txt,
    pub tax: Txt,
    pub category: Txt,
    pub rate: Txt,
    pub reason: Txt,
    pub reason_code: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct ELine {
    pub id: Txt,
    pub note: Txt,
    pub quantity: Txt,
    pub unit: Txt,
    pub net: Txt,
    pub order_line: Txt,
    pub period: Option<Period>,
    pub allowances: Vec<AllowanceCharge>,
    pub price: Txt,
    pub gross_price: Txt,
    pub price_discount: Txt,
    pub base_quantity: Txt,
    pub base_unit: Txt,
    pub name: Txt,
    pub description: Txt,
    pub seller_item_id: Txt,
    pub buyer_item_id: Txt,
    pub standard_id: Option<Scheme>,
    pub category: Txt,
    pub rate: Txt,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: Txt,
    pub description: Txt,
    pub url: Txt,
    pub filename: Txt,
    pub mime: Txt,
}
