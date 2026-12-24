// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::save_as;
use crate::core::books::{self, Basis, Booked, Csv, Expense, Summary};
use crate::db::types::Profile;
use crate::error::{Res, fail};
use crate::state::AppState;
use jiff::civil::Date;
use serde::Deserialize;
use tauri::State;

/// English-speaking countries use a decimal point and commas between columns.
pub fn csv_style(p: &Profile) -> Csv {
    Csv {
        continental: !["GB", "IE", "MT", "US", "CA", "AU", "NZ"]
            .contains(&p.seller.address.country.as_str()),
    }
}

fn period(from: &str, to: &str) -> Res<(Date, Date)> {
    match (from.parse::<Date>(), to.parse::<Date>()) {
        (Ok(a), Ok(b)) if a <= b => Ok((a, b)),
        _ => fail("Choose a start date that is not after the end date."),
    }
}

#[tauri::command]
pub async fn report(
    s: State<'_, AppState>,
    from: String,
    to: String,
    basis: Basis,
) -> Res<Summary> {
    let (a, b) = period(&from, &to)?;
    let st = s.store();
    Ok(books::summary(
        &st.booked()?,
        &st.all::<Expense>()?,
        a,
        b,
        basis,
    ))
}

#[derive(Clone, Copy, Debug, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Sheet {
    Documents,
    Payments,
    Expenses,
    Datev,
}

#[tauri::command]
pub async fn export_books(
    s: State<'_, AppState>,
    sheet: Sheet,
    from: String,
    to: String,
) -> Res<Option<String>> {
    let (a, b) = period(&from, &to)?;
    let within = |d: &str| d.parse::<Date>().is_ok_and(|d| d >= a && d <= b);
    let (name, bytes) = {
        let st = s.store();
        let p = st.profile()?;
        let csv = csv_style(&p);
        let docs = st.booked()?;
        let mut costs: Vec<Expense> = st.all()?;
        costs.retain(|e| within(&e.date));
        costs.sort_by(|a, b| a.date.cmp(&b.date));
        let span = format!("{a} to {b}");
        match sheet {
            Sheet::Documents => {
                let docs: Vec<Booked> = docs
                    .into_iter()
                    .filter(|d| within(&d.doc.issue_date))
                    .collect();
                (
                    format!("Invoices {span}.csv"),
                    books::documents_csv(&docs, csv)?,
                )
            }
            Sheet::Payments => {
                let mut docs = docs;
                docs.iter_mut()
                    .for_each(|d| d.payments.retain(|p| within(&p.date)));
                (
                    format!("Payments {span}.csv"),
                    books::payments_csv(&docs, csv)?,
                )
            }
            Sheet::Expenses => (
                format!("Expenses {span}.csv"),
                books::expenses_csv(&costs, &p.currency, csv)?,
            ),
            Sheet::Datev => {
                if p.currency != "EUR" {
                    return fail("The DATEV export needs euro as your home currency.");
                }
                let stamp = jiff::ZonedDateTime::now()
                    .strftime("%Y%m%d%H%M%S000")
                    .to_string();
                (
                    format!(
                        "EXTF_Buchungsstapel_{}_{}.csv",
                        a.strftime("%Y%m%d"),
                        b.strftime("%Y%m%d")
                    ),
                    books::datev(&docs, &costs, a, b, &p.datev, &stamp)?,
                )
            }
        }
    };
    save_as(&s, &name, &bytes)
}
