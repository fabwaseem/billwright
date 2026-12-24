// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! One folder for the tax adviser: everything of a period, named so that a person finds
//! it, with a list that ties bank movements, documents and VAT boxes together.

use super::Store;
use super::bank::{BankRow, LineState};
use super::closing::{Closing, PointKind, span};
use super::types::Received;
use crate::core::bank::fold;
use crate::core::books::{self, Booked, Csv, Expense};
use crate::core::doc::Lang;
use crate::core::money::{Dec, format as figure};
use crate::core::pdf::{Record, Section, record};
use crate::error::{AppError, Res};
use jiff::civil::Date;
use serde::Serialize;
use specta::Type;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Handover {
    pub path: String,
    pub invoices: u32,
    pub receipts: u32,
    pub statements: u32,
}

fn bad(e: impl std::fmt::Display) -> AppError {
    tracing::error!("handover: {e}");
    AppError::new(
        "The folder could not be written. Check the drive and choose another place, then try again.",
    )
}

/// Letters every program can take in a file name, and never a path.
fn plain_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.()&+,".contains(c) {
                c
            } else {
                '-'
            }
        })
        .take(90)
        .collect();
    t.trim_matches([' ', '.', '-']).to_owned()
}

fn extension(name: &str, mime: &str) -> &'static str {
    match mime {
        "application/pdf" => ".pdf",
        "image/png" => ".png",
        "image/jpeg" => ".jpg",
        "application/xml" => ".xml",
        "application/zip" => ".zip",
        _ if name.to_lowercase().ends_with(".csv") => ".csv",
        _ if name.to_lowercase().ends_with(".xml") => ".xml",
        _ => ".sta",
    }
}

struct Pack<W: Write + std::io::Seek> {
    zip: zip::ZipWriter<W>,
    used: HashSet<String>,
}
impl<W: Write + std::io::Seek> Pack<W> {
    /// Write a file and return the name it got.
    fn add(&mut self, folder: &str, stem: &str, ext: &str, bytes: &[u8]) -> Res<String> {
        let stem = plain_name(stem);
        let mut name = format!("{folder}{stem}{ext}");
        let mut n = 2;
        while !self.used.insert(fold(&name)) {
            name = format!("{folder}{stem} ({n}){ext}");
            n += 1;
        }
        self.zip
            .start_file(&name, SimpleFileOptions::default())
            .map_err(bad)?;
        self.zip.write_all(bytes)?;
        Ok(name)
    }
}

fn utc() -> (u16, u8, u8, u8, u8, u8) {
    let t = jiff::tz::TimeZone::UTC.to_datetime(jiff::Timestamp::now());
    (
        t.year() as u16,
        t.month() as u8,
        t.day() as u8,
        t.hour() as u8,
        t.minute() as u8,
        t.second() as u8,
    )
}

impl Store {
    pub fn hand_over(&self, id: &str, to: &Path, csv: Csv) -> Res<Handover> {
        let (from, until) = span(id)?;
        let within = |d: &str| d.parse::<Date>().is_ok_and(|d| d >= from && d <= until);
        let bank = self.bank()?;
        let closing = self.closing_with(id, &bank)?;
        let p = self.profile()?;
        let dir = to.parent().ok_or("Choose a folder to save to.")?;
        let mut z = Pack {
            zip: zip::ZipWriter::new(tempfile::NamedTempFile::new_in(dir)?),
            used: HashSet::new(),
        };
        let docs = self.booked()?;
        let mut costs: Vec<Expense> = self.all()?;
        costs.retain(|e| within(&e.date));
        costs.sort_by(|a, b| a.date.cmp(&b.date).then(a.supplier.cmp(&b.supplier)));
        let mine: Vec<&BankRow> = {
            let mut v: Vec<_> = bank
                .rows
                .iter()
                .filter(|r| within(&r.line.entry.date))
                .collect();
            v.reverse();
            v
        };

        let mut files: HashMap<String, String> = HashMap::new();
        let mut out = Handover {
            path: to.to_string_lossy().into_owned(),
            invoices: 0,
            receipts: 0,
            statements: 0,
        };
        for b in docs.iter().filter(|b| within(&b.doc.issue_date)) {
            let stem = format!("{} {} {}", b.doc.issue_date, b.doc.number, b.doc.buyer.name);
            let (_, pdf) = self.pdf(&b.id)?;
            let name = z.add("Invoices/", &stem, ".pdf", &pdf)?;
            files.insert(b.id.clone(), name);
            let xml: Option<String> = self
                .conn
                .query_row("SELECT xml_sha FROM documents WHERE id=?1", [&b.id], |r| {
                    r.get(0)
                })
                .ok()
                .filter(|s: &String| !s.is_empty());
            if let Some(x) = xml {
                z.add("Invoices/", &stem, ".xml", &self.get_file(&x)?.2)?;
            }
            out.invoices += 1;
        }
        for e in &costs {
            let mut sha = e.receipt.clone();
            if sha.is_empty()
                && let Some(r) = self.one::<Received>(&e.received_id)?
            {
                sha = r.file;
            }
            if sha.is_empty() {
                continue;
            }
            // One damaged receipt must not keep the rest from the adviser.
            let Ok((name, mime, bytes)) = self.get_file(&sha) else {
                continue;
            };
            let stem = format!("{} {} {}", e.date, e.supplier, e.reference);
            let name = z.add("Receipts/", &stem, extension(&name, &mime), &bytes)?;
            files.insert(e.id.clone(), name);
            out.receipts += 1;
        }
        let mut given: HashSet<&str> = HashSet::new();
        for s in bank.statements.iter().filter(|s| {
            s.from.as_str() <= closing.sheet.to.as_str()
                && s.to.as_str() >= closing.sheet.from.as_str()
        }) {
            if given.insert(&s.file)
                && let Ok((name, mime, bytes)) = self.get_file(&s.file)
            {
                let stem = name
                    .rsplit_once('.')
                    .map_or(name.as_str(), |x| x.0)
                    .to_owned();
                z.add("Bank/", &stem, extension(&name, &mime), &bytes)?;
                out.statements += 1;
            }
        }

        let issued: Vec<Booked> = docs
            .iter()
            .filter(|d| within(&d.doc.issue_date))
            .cloned()
            .collect();
        let mut paid = docs.clone();
        paid.iter_mut()
            .for_each(|d| d.payments.retain(|p| within(&p.date)));
        z.add(
            "Lists/",
            "Invoices",
            ".csv",
            &books::documents_csv(&issued, csv)?,
        )?;
        z.add(
            "Lists/",
            "Payments",
            ".csv",
            &books::payments_csv(&paid, csv)?,
        )?;
        z.add(
            "Lists/",
            "Expenses",
            ".csv",
            &books::expenses_csv(&costs, &p.currency, csv)?,
        )?;
        z.add(
            "Lists/",
            "Bank movements with their documents",
            ".csv",
            &movements(&mine, &files, csv)?,
        )?;
        if closing.german {
            z.add(
                "Lists/",
                "VAT return by box",
                ".csv",
                &boxes(&closing, csv)?,
            )?;
            if p.currency == "EUR" {
                let stamp = jiff::ZonedDateTime::now()
                    .strftime("%Y%m%d%H%M%S000")
                    .to_string();
                // Odd account settings must not stop the rest.
                if let Ok(b) = books::datev(&docs, &costs, from, until, &p.datev, &stamp) {
                    let name = format!(
                        "EXTF_Buchungsstapel_{}_{}",
                        from.strftime("%Y%m%d"),
                        until.strftime("%Y%m%d")
                    );
                    z.add("Lists/", &name, ".csv", &b)?;
                }
            }
        }
        let sheet = overview(&closing, &p.seller.name, &p.currency, csv.continental)?;
        z.add("", &format!("Overview {id}"), ".pdf", &sheet)?;
        let tmp = z.zip.finish().map_err(bad)?;
        tmp.as_file().sync_all()?;
        tmp.persist(to).map_err(|e| AppError::from(e.error))?;
        Ok(out)
    }

    pub fn vat_pdf(&self, id: &str, continental: bool) -> Res<Vec<u8>> {
        let p = self.profile()?;
        Ok(overview(
            &self.closing(id)?,
            &p.seller.name,
            &p.currency,
            continental,
        )?)
    }
}

fn movements(rows: &[&BankRow], files: &HashMap<String, String>, csv: Csv) -> Res<Vec<u8>> {
    let mut out = vec![books::header(&[
        "Date",
        "Value date",
        "Name",
        "IBAN",
        "Purpose",
        "Amount",
        "Currency",
        "State",
        "Document",
        "Part",
        "File",
    ])];
    for r in rows {
        let e = &r.line.entry;
        let base = vec![
            e.date.clone(),
            e.value_date.clone(),
            books::safe(&e.name),
            e.iban.clone(),
            books::safe(&e.purpose),
            csv.num(e.amount.0),
            e.currency.clone(),
        ];
        let mut push = |state: &str, doc: &str, part: String, file: String| {
            let mut v = base.clone();
            v.extend([state.into(), books::safe(doc), part, file]);
            out.push(v);
        };
        for p in &r.line.parts {
            let key = if p.document_id.is_empty() {
                &p.id
            } else {
                &p.document_id
            };
            push(
                "explained",
                &p.label,
                csv.num(p.amount.0),
                files.get(key).cloned().unwrap_or_default(),
            );
        }
        match r.state {
            LineState::Aside => push(
                "set aside",
                &r.line.aside,
                csv.num(r.rest.0.abs()),
                String::new(),
            ),
            LineState::Open => push("open", "", csv.num(r.rest.0.abs()), String::new()),
            LineState::Booked => {}
        }
    }
    Ok(csv.write(out)?)
}

fn boxes(c: &Closing, csv: Csv) -> Res<Vec<u8>> {
    let mut out = vec![books::header(&[
        "Box", "Meaning", "Document", "Party", "Date", "Net", "VAT",
    ])];
    for b in &c.sheet.boxes {
        let code = [b.base_box.as_str(), b.tax_box.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("/");
        for p in &b.proofs {
            out.push(vec![
                code.clone(),
                b.label.clone(),
                books::safe(&p.number),
                books::safe(&p.party),
                p.date.clone(),
                csv.num(p.base.0),
                csv.num(p.tax.0),
            ]);
        }
    }
    Ok(csv.write(out)?)
}

fn overview(c: &Closing, who: &str, currency: &str, continental: bool) -> Result<Vec<u8>, String> {
    let lang = if continental { Lang::De } else { Lang::En };
    let n = |d: Dec| figure(d.0, 2, lang);
    let whole = |d: Dec| figure(d.0, 0, lang);
    let mut sections = vec![];
    if c.german {
        let mut rows = vec![];
        for b in &c.sheet.boxes {
            rows.push(vec![
                b.label.clone(),
                b.base_box.clone(),
                b.base.map(whole).unwrap_or_default(),
                b.tax_box.clone(),
                b.tax
                    .map(|t| {
                        let t = if b.deduct { Dec(-t.0) } else { t };
                        n(t)
                    })
                    .unwrap_or_default(),
            ]);
        }
        sections.push(Section {
            title: "VAT return, box by box".into(),
            intro: format!(
                "Prepared by Billwright from the documents listed below. Not sent to the tax office. Net amounts are in whole {currency} as the form asks. {}",
                c.sheet.notes.join(" ")
            ),
            head: vec![
                ("Meaning", 5.4, false),
                ("Box", 0.8, true),
                ("Net", 1.6, true),
                ("Box", 0.8, true),
                ("VAT", 1.7, true),
            ],
            rows,
            sum: Some(vec![
                if c.sheet.payable.0.is_sign_negative() {
                    "To get back".into()
                } else {
                    "To pay".into()
                },
                String::new(),
                String::new(),
                "83".into(),
                n(c.sheet.payable),
            ]),
        });
        if !c.sheet.eu_sales.is_empty() {
            sections.push(Section {
                title: "EU sales list".into(),
                intro: String::new(),
                head: vec![
                    ("VAT ID", 2.4, false),
                    ("Client", 4.0, false),
                    ("Kind", 1.6, false),
                    ("Amount", 1.6, true),
                ],
                rows: c
                    .sheet
                    .eu_sales
                    .iter()
                    .map(|e| {
                        vec![
                            if e.vat_id.is_empty() {
                                "missing".into()
                            } else {
                                e.vat_id.clone()
                            },
                            e.client.clone(),
                            if e.goods { "Goods" } else { "Services" }.into(),
                            whole(e.amount),
                        ]
                    })
                    .collect(),
                sum: None,
            });
        }
    }
    let mut rows = vec![];
    for p in &c.points {
        for i in &p.items {
            rows.push(vec![
                match p.kind {
                    PointKind::Statements => "Bank statement missing",
                    PointKind::Movements => "Movement without a document",
                    PointKind::Waiting => "Receipt not booked",
                    PointKind::Received => "E-invoice not booked",
                    PointKind::NoReceipt => "Expense without a receipt",
                    PointKind::Drafts => "Invoice still a draft",
                }
                .into(),
                i.date.clone(),
                i.label.clone(),
                if i.amount.0.is_zero() {
                    String::new()
                } else {
                    n(i.amount)
                },
            ]);
        }
    }
    sections.push(Section {
        title: if rows.is_empty() {
            "Nothing is open".into()
        } else {
            format!("Still open: {}", rows.len())
        },
        intro: format!(
            "{} of {} bank movements in this period are explained by a document or set aside.",
            c.explained, c.movements
        ),
        head: if rows.is_empty() {
            vec![]
        } else {
            vec![
                ("What", 3.0, false),
                ("Date", 1.3, false),
                ("Who", 4.0, false),
                ("Amount", 1.5, true),
            ]
        },
        rows,
        sum: None,
    });
    for b in c.sheet.boxes.iter().filter(|_| c.german) {
        let code = if b.base_box.is_empty() {
            &b.tax_box
        } else {
            &b.base_box
        };
        let base: rust_decimal::Decimal = b.proofs.iter().map(|p| p.base.0).sum();
        let tax: rust_decimal::Decimal = b.proofs.iter().map(|p| p.tax.0).sum();
        sections.push(Section {
            title: format!("Box {code}: {}", b.label),
            intro: String::new(),
            head: vec![
                ("Date", 1.4, false),
                ("Document", 2.2, false),
                ("Party", 4.0, false),
                ("Net", 1.6, true),
                ("VAT", 1.5, true),
            ],
            rows: b
                .proofs
                .iter()
                .map(|p| {
                    vec![
                        p.date.clone(),
                        p.number.clone(),
                        p.party.clone(),
                        n(p.base),
                        n(p.tax),
                    ]
                })
                .collect(),
            sum: Some(vec![
                String::new(),
                String::new(),
                String::new(),
                n(Dec(base)),
                n(Dec(tax)),
            ]),
        });
    }
    record(&Record {
        who: who.into(),
        title: named(&c.id),
        line: format!("{} to {}", c.sheet.from, c.sheet.to),
        sections,
        created: utc(),
    })
}

/// `2026-11` as `November 2026`.
fn named(id: &str) -> String {
    const M: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let Some((y, p)) = id.split_once('-') else {
        return id.into();
    };
    match p.strip_prefix('Q') {
        Some(q) => format!("Quarter {q}, {y}"),
        None => p
            .parse::<usize>()
            .ok()
            .and_then(|m| M.get(m.wrapping_sub(1)))
            .map_or_else(|| id.into(), |m| format!("{m} {y}")),
    }
}
