// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! What the window and the database exchange.

use crate::core::books::{Datev, Payment};
use crate::core::doc::{Bank, DocKind, Document, Lang, Party, Template, Totals, Treatment};
use crate::core::einvoice::model::EInvoice;
use crate::core::einvoice::rules::Report;
use crate::core::money::Dec;
use crate::core::recurring::Every;
use crate::core::vat::Filing;
use serde::{Deserialize, Serialize};
use specta::Type;

/// Which file the client receives.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    /// ZUGFeRD / Factur-X: a PDF with the XML inside.
    #[default]
    Hybrid,
    XrechnungCii,
    XrechnungUbl,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hybrid => "hybrid",
            Self::XrechnungCii => "xrechnungCii",
            Self::XrechnungUbl => "xrechnungUbl",
        }
    }
    pub fn parse(s: &str) -> Self {
        [Self::XrechnungCii, Self::XrechnungUbl]
            .into_iter()
            .find(|f| f.as_str() == s)
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Numbering {
    pub invoice: String,
    pub credit_note: String,
    pub quote: String,
    /// First number of a series that has not been used yet, for people switching over.
    pub invoice_start: u32,
    pub credit_note_start: u32,
    pub quote_start: u32,
}

impl Default for Numbering {
    fn default() -> Self {
        Self {
            invoice: "INV-{YYYY}-{NNNN}".into(),
            credit_note: "CN-{YYYY}-{NNNN}".into(),
            quote: "Q-{YYYY}-{NNNN}".into(),
            invoice_start: 1,
            credit_note_start: 1,
            quote_start: 1,
        }
    }
}

/// The user's own business and how their documents start out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub seller: Party,
    pub bank: Bank,
    pub logo: String,
    pub accent: String,
    pub template: Template,
    pub language: Lang,
    pub currency: String,
    pub payment_days: u32,
    pub vat_rates: Vec<Dec>,
    pub treatment: Treatment,
    pub format: Format,
    pub numbering: Numbering,
    pub closing_en: String,
    pub closing_de: String,
    pub closing_fr: String,
    pub skonto_days: u32,
    pub skonto_percent: Dec,
    pub paid_basis: bool,
    /// How often the VAT return is due, and whether the standing extension applies.
    pub filing: Filing,
    pub extended: bool,
    pub datev: Datev,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            seller: Party::default(),
            bank: Bank::default(),
            logo: String::new(),
            accent: "#6B1E28".into(),
            template: Template::Engraved,
            language: Lang::En,
            currency: "EUR".into(),
            payment_days: 14,
            vat_rates: vec![],
            treatment: Treatment::Domestic,
            format: Format::Hybrid,
            numbering: Numbering::default(),
            closing_en: String::new(),
            closing_de: String::new(),
            closing_fr: String::new(),
            skonto_days: 0,
            skonto_percent: Dec::default(),
            paid_basis: false,
            filing: Filing::Quarter,
            extended: false,
            datev: Datev::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Client {
    pub id: String,
    pub party: Party,
    pub language: Lang,
    pub currency: String,
    pub treatment: Treatment,
    pub format: Format,
    pub payment_days: u32,
    /// Leitweg-ID or another reference the client asks for (BT-10).
    pub buyer_reference: String,
    pub notes: String,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            id: String::new(),
            party: Party::default(),
            language: Lang::En,
            currency: "EUR".into(),
            treatment: Treatment::Domestic,
            format: Format::Hybrid,
            payment_days: 14,
            buyer_reference: String::new(),
            notes: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: String,
    pub unit: String,
    pub unit_price: Dec,
    pub vat_rate: Dec,
    pub vat_exempt: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Recurring {
    pub id: String,
    pub name: String,
    pub client_id: String,
    pub document: Document,
    pub format: Format,
    pub every: Every,
    /// First day of the first period.
    pub start: String,
    /// Last day a draft may be made. Empty means no end.
    pub until: String,
    pub paused: bool,
    /// How many drafts exist so far.
    pub runs: i32,
    /// Filled in when read.
    pub next: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Received {
    pub id: String,
    pub file_name: String,
    pub added_at: String,
    /// The file as it came, and its XML part.
    pub file: String,
    pub xml: String,
    pub is_pdf: bool,
    pub invoice: EInvoice,
    pub expense_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReceivedView {
    pub received: Received,
    pub report: Report,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Draft,
    Open,
    Overdue,
    Paid,
    /// Cancelled in full by credit notes.
    Credited,
    Sent,
    Accepted,
    Declined,
    /// A credit note that nothing is owed on.
    Settled,
}

/// One line of the ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub kind: DocKind,
    pub status: Status,
    pub number: String,
    pub client_id: String,
    pub client: String,
    pub subject: String,
    pub issue_date: String,
    pub due_date: String,
    pub currency: String,
    pub gross: Dec,
    pub home_gross: Dec,
    /// Still owed to the user; on a credit note, still owed to the client.
    pub open: Dec,
    pub days_late: i32,
    /// Highest reminder sent, if any.
    pub reminders: u8,
    pub sent: bool,
    pub source_id: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Letter {
    pub level: u8,
    pub at: String,
}

/// Everything the page needs about one document.
#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Full {
    pub row: Row,
    pub document: Document,
    pub format: Format,
    pub totals: Totals,
    pub payments: Vec<Payment>,
    pub letters: Vec<Letter>,
    pub related: Vec<Row>,
    pub issued_at: String,
    pub body_sha: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub subject: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub entries: u32,
    pub documents: u32,
    pub files: u32,
    pub problems: Vec<Problem>,
    /// Hash of the last entry. Written down elsewhere, it proves what the log said.
    pub fingerprint: String,
}
