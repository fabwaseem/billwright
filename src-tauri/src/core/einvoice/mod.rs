// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! EN 16931 invoices: semantic model, UBL and CII syntax, and business rules.
pub mod build;
pub mod cii;
pub mod codes;
pub mod model;
#[cfg(test)]
mod official;
pub mod read;
pub mod rules;
#[cfg(test)]
pub mod tests;
pub mod ubl;
pub mod xml;

pub use build::{Profile, from_document};
pub use model::*;
