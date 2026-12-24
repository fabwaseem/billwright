// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Look inside PDFs: find the embedded invoice and draw pages for the screen.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use lopdf::{Dictionary, Document, Object};

const NAMES: [&str; 5] = [
    "factur-x.xml",
    "xrechnung.xml",
    "zugferd-invoice.xml",
    "order-x.xml",
    "ZUGFeRD-invoice.xml",
];

fn resolve<'a>(d: &'a Document, o: &'a Object) -> &'a Object {
    match o {
        Object::Reference(id) => d.get_object(*id).unwrap_or(o),
        o => o,
    }
}

fn dict<'a>(d: &'a Document, o: &'a Object) -> Option<&'a Dictionary> {
    resolve(d, o).as_dict().ok()
}

fn spec(d: &Document, fs: &Dictionary) -> Option<(String, Vec<u8>)> {
    let name = [b"UF".as_slice(), b"F"]
        .iter()
        .find_map(|k| fs.get(k).ok())
        .and_then(|o| lopdf::decode_text_string(resolve(d, o)).ok())?;
    let ef = dict(d, fs.get(b"EF").ok()?)?;
    let file = ef.get(b"F").or_else(|_| ef.get(b"UF")).ok()?;
    let data = resolve(d, file)
        .as_stream()
        .ok()?
        .get_plain_content()
        .ok()?;
    Some((name, data))
}

fn walk(d: &Document, node: &Dictionary, depth: u8, out: &mut Vec<(String, Vec<u8>)>) {
    if depth > 16 || out.len() > 200 {
        return;
    }
    if let Some(names) = node
        .get(b"Names")
        .ok()
        .and_then(|o| resolve(d, o).as_array().ok())
    {
        out.extend(
            names
                .iter()
                .filter_map(|o| dict(d, o))
                .filter_map(|f| spec(d, f)),
        );
    }
    if let Some(kids) = node
        .get(b"Kids")
        .ok()
        .and_then(|o| resolve(d, o).as_array().ok())
    {
        for k in kids.iter().filter_map(|k| dict(d, k)) {
            walk(d, k, depth + 1, out);
        }
    }
}

/// The invoice XML inside a hybrid PDF, with its file name.
pub fn extract_xml(pdf: &[u8]) -> Result<Option<(String, Vec<u8>)>, String> {
    let d = Document::load_mem(pdf)
        .map_err(|e| format!("This PDF cannot be opened ({e}). It may be damaged or encrypted."))?;
    let mut files = vec![];
    if let Ok(cat) = d.catalog() {
        if let Some(tree) = cat
            .get(b"Names")
            .ok()
            .and_then(|n| dict(&d, n))
            .and_then(|n| n.get(b"EmbeddedFiles").ok())
            .and_then(|e| dict(&d, e))
        {
            walk(&d, tree, 0, &mut files);
        }
        if let Some(af) = cat
            .get(b"AF")
            .ok()
            .and_then(|a| resolve(&d, a).as_array().ok())
        {
            files.extend(
                af.iter()
                    .filter_map(|o| dict(&d, o))
                    .filter_map(|f| spec(&d, f)),
            );
        }
    }
    let known = files
        .iter()
        .position(|(n, _)| NAMES.iter().any(|k| k.eq_ignore_ascii_case(n)));
    let any = known.or_else(|| {
        files.iter().position(|(n, b)| {
            n.to_lowercase().ends_with(".xml")
                && std::str::from_utf8(b)
                    .is_ok_and(|s| crate::core::einvoice::read::parse(s).is_ok())
        })
    });
    Ok(any.map(|i| files.swap_remove(i)))
}

fn open(pdf: Vec<u8>) -> Result<Pdf, String> {
    Pdf::new(pdf)
        .map_err(|_| "This PDF cannot be displayed. It may be damaged or encrypted.".into())
}

pub fn page_count(pdf: Vec<u8>) -> Result<usize, String> {
    Ok(open(pdf)?.pages().len())
}

/// Draw one page as PNG at `scale` pixels per point.
pub fn page_png(pdf: Vec<u8>, index: usize, scale: f32) -> Result<Vec<u8>, String> {
    let pdf = open(pdf)?;
    let page = pdf.pages().get(index).ok_or("That page does not exist.")?;
    let (w, h) = page.render_dimensions();
    let scale = scale.clamp(0.1, 6.0).min(6000.0 / w.max(h).max(1.0));
    let cache = RenderCache::new();
    let map = hayro::render(
        page,
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    map.into_png()
        .map_err(|_| "This page could not be drawn.".into())
}
