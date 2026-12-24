// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Invoice pages as PDF/A-3b, with the e-invoice XML embedded.
mod hybrid;
mod layout;
mod read;
mod record;
#[cfg(test)]
mod tests;
mod text;

pub use hybrid::{Attachment, Level};
pub use layout::{Look, Render, render, tidy_logo};
pub use read::{extract_xml, page_count, page_png};
pub use record::{Record, Section, record};
