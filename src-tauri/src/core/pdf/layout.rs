// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Page layout. Everything is measured first and drawn afterwards, so page numbers
//! and totals are known before the first page is written.

use super::hybrid::{self, Attachment};
use super::text::{self, F, Shaped, shape, wrap};
use crate::core::doc::{DocKind, Document, Lang, Template, Totals, VatCategory, totals};
use crate::core::wording::{self, W, w};
use crate::core::{epc, iban, money};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use rust_decimal::Decimal;

pub(super) const PW: f32 = 595.28;
pub(super) const PH: f32 = 841.89;
pub(super) const ML: f32 = 58.0;
pub(super) const MR: f32 = PW - 52.0;
pub(super) const TOP: f32 = 52.0;
pub(super) const FOOT: f32 = PH - 92.0;

pub(super) type Rgb = (u8, u8, u8);
pub(super) const INK: Rgb = (0x24, 0x1e, 0x1a);
pub(super) const MUTED: Rgb = (0x6b, 0x60, 0x55);
pub(super) const HAIR: Rgb = (0xc8, 0xbb, 0xa5);

/// Letterhead settings that are not part of the invoice data.
#[derive(Clone, Default)]
pub struct Look {
    /// `#RRGGBB`, used for the seal colour on the page.
    pub accent: String,
    /// PNG or JPEG bytes.
    pub logo: Option<Vec<u8>>,
}

pub struct Render<'a> {
    pub doc: &'a Document,
    pub look: &'a Look,
    /// Open amount for the payment code. Falls back to the total.
    pub open: Option<Decimal>,
    pub draft: bool,
    pub attachment: Option<Attachment>,
    /// Year, month, day, hour, minute, second in UTC.
    pub created: (u16, u8, u8, u8, u8, u8),
}

pub(super) enum Op {
    Text(f32, f32, f32, Rgb, Shaped),
    Rect(f32, f32, f32, f32, Rgb),
    Logo(f32, f32, f32, f32),
    Code(f32, f32, f32, usize, Vec<bool>),
}

pub(super) struct Page {
    pub ops: Vec<Vec<Op>>,
    pub y: f32,
}

#[derive(Clone, Copy)]
pub(super) struct S(pub F, pub f32, pub Rgb);

impl Page {
    fn op(&mut self, o: Op) {
        if let Some(p) = self.ops.last_mut() {
            p.push(o);
        }
    }
    pub fn left(&mut self, x: f32, y: f32, s: S, t: &str) {
        if !t.is_empty() {
            self.op(Op::Text(x, y, s.1, s.2, shape(s.0, t)));
        }
    }
    pub fn right(&mut self, x: f32, y: f32, s: S, t: &str) {
        let g = shape(s.0, t);
        self.op(Op::Text(x - g.width * s.1, y, s.1, s.2, g));
    }
    fn centre(&mut self, x: f32, y: f32, s: S, t: &str) {
        let g = shape(s.0, t);
        self.op(Op::Text(x - g.width * s.1 / 2.0, y, s.1, s.2, g));
    }
    pub fn rule(&mut self, x0: f32, x1: f32, y: f32, h: f32, c: Rgb) {
        self.op(Op::Rect(x0, y, x1 - x0, h, c));
    }
    pub fn paragraph(&mut self, x: f32, max: f32, s: S, lead: f32, t: &str) {
        for l in wrap(s.0, s.1, t, max) {
            self.left(x, self.y, s, &l);
            self.y += lead;
        }
    }
}

struct Style {
    body: F,
    strong: F,
    label: F,
    title: F,
    accent: Rgb,
    lang: Lang,
}

fn colour(s: &str) -> Rgb {
    let h = s.trim_start_matches('#');
    let p = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
    match (h.len(), p(0), p(2), p(4)) {
        (6, Some(r), Some(g), Some(b)) => (r, g, b),
        _ => (0x6b, 0x1e, 0x28),
    }
}

fn address_lines(a: &crate::core::doc::Address, home: &str) -> Vec<String> {
    let mut v: Vec<String> = [&a.line1, &a.line2]
        .iter()
        .map(|s| s.trim().to_owned())
        .collect();
    v.push(
        format!("{} {}", a.postcode.trim(), a.city.trim())
            .trim()
            .to_owned(),
    );
    v.push(a.region.trim().to_owned());
    if a.country != home {
        v.push(country_name(&a.country));
    }
    v.retain(|s| !s.is_empty());
    v
}

/// Postal practice is the destination country in capitals; codes we do not know print as is.
fn country_name(code: &str) -> String {
    match code {
        "DE" => "DEUTSCHLAND",
        "FR" => "FRANCE",
        "AT" => "ÖSTERREICH",
        "CH" => "SCHWEIZ / SUISSE",
        "BE" => "BELGIQUE / BELGIË",
        "NL" => "NEDERLAND",
        "LU" => "LUXEMBOURG",
        "IT" => "ITALIA",
        "ES" => "ESPAÑA",
        "PT" => "PORTUGAL",
        "PL" => "POLSKA",
        "CZ" => "ČESKO",
        "DK" => "DANMARK",
        "SE" => "SVERIGE",
        "FI" => "SUOMI",
        "NO" => "NORGE",
        "IE" => "IRELAND",
        "GB" => "UNITED KINGDOM",
        "US" => "UNITED STATES",
        c => c,
    }
    .into()
}

fn money_text(d: Decimal, cur: &str, l: Lang) -> String {
    let n = money::format(d, 2, l);
    match (cur, l) {
        ("EUR", Lang::En) => format!("€{n}").replace("€\u{2212}", "\u{2212}€"),
        ("EUR", _) => format!("{n}\u{a0}€"),
        ("GBP", Lang::En) => format!("£{n}").replace("£\u{2212}", "\u{2212}£"),
        ("USD", Lang::En) => format!("${n}").replace("$\u{2212}", "\u{2212}$"),
        (c, Lang::En) => format!("{c}\u{a0}{n}"),
        (c, _) => format!("{n}\u{a0}{c}"),
    }
}

/// Any PNG or JPEG as a plain 8-bit PNG no larger than print needs. Colour profiles, CMYK,
/// 16-bit channels and smoothing flags are what PDF/A objects to, and they stay behind.
pub fn tidy_logo(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width().max(img.height()) > 1200 {
        img.resize(1200, 1200, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgba8(img.to_rgba8())
        .write_to(&mut out, image::ImageFormat::Png)
        .ok()?;
    Some(out.into_inner())
}

fn image(bytes: &[u8]) -> Option<(Image, f32, f32)> {
    let img = if bytes.starts_with(b"\x89PNG") {
        Image::from_png(bytes.to_vec().into(), false).ok()?
    } else {
        Image::from_jpeg(bytes.to_vec().into(), false).ok()?
    };
    let (w, h) = img.size();
    (w > 0 && h > 0).then_some((img, w as f32, h as f32))
}

pub fn render(r: &Render) -> Result<Vec<u8>, String> {
    let d = r.doc;
    let t = totals(d);
    let plain = d.template == Template::Plain;
    let st = Style {
        body: if plain { F::Sans } else { F::Serif },
        strong: if plain { F::SansBold } else { F::Semi },
        label: if plain { F::Sans } else { F::Italic },
        title: if plain { F::SansBold } else { F::Display },
        accent: colour(&r.look.accent),
        lang: d.language,
    };
    let logo = r.look.logo.as_deref().and_then(image);
    let mut p = Page {
        ops: vec![vec![]],
        y: TOP,
    };
    letterhead(&mut p, r, &st, logo.as_ref().map(|l| (l.1, l.2)));
    opening(&mut p, r, &st);
    table(&mut p, d, &t, &st);
    sums(&mut p, r, &t, &st);
    closing(&mut p, r, &t, &st);
    let pages = p.ops.len();
    for i in 0..pages {
        footer(&mut p, r, &st, i, pages);
    }
    draw(r, p.ops, logo.map(|l| l.0))
}

fn letterhead(p: &mut Page, r: &Render, st: &Style, logo: Option<(f32, f32)>) {
    let s = &r.doc.seller;
    let mut contact: Vec<String> = vec![s.address.line1.clone(), s.address.line2.clone()];
    contact.push(
        format!("{} {}", s.address.postcode, s.address.city)
            .trim()
            .into(),
    );
    let mut reach = vec![s.phone.clone(), s.email.clone()];
    contact.retain(|x| !x.trim().is_empty());
    reach.retain(|x| !x.trim().is_empty());
    let fit = |w: f32, h: f32, mw: f32, mh: f32| {
        let k = (mw / w).min(mh / h);
        (w * k, h * k)
    };
    match r.doc.template {
        Template::Engraved => {
            let mid = (ML + MR) / 2.0;
            let mut y = TOP;
            if let Some((w, h)) = logo {
                let (w, h) = fit(w, h, 150.0, 44.0);
                p.op(Op::Logo(mid - w / 2.0, y - 14.0, w, h));
                y += h;
            }
            let size = fit_size(st.title, &s.name, 25.0, MR - ML);
            y += 14.0;
            p.centre(mid, y, S(st.title, size, INK), &s.name);
            y += 17.0;
            let line = contact
                .iter()
                .chain(&reach)
                .cloned()
                .collect::<Vec<_>>()
                .join("  ·  ");
            for l in wrap(F::Serif, 9.0, &line, MR - ML - 40.0) {
                p.centre(mid, y, S(F::Serif, 9.0, MUTED), &l);
                y += 12.0;
            }
            p.rule(ML, MR, y, 1.1, st.accent);
            p.rule(ML, MR, y + 2.6, 0.4, st.accent);
            p.y = y + 30.0;
        }
        Template::Ledger => {
            let mut y = TOP + 4.0;
            let mut x = ML;
            if let Some((w, h)) = logo {
                let (w, h) = fit(w, h, 110.0, 46.0);
                p.op(Op::Logo(ML, TOP - 14.0, w, h));
                x += w + 14.0;
            }
            let size = fit_size(st.title, &s.name, 21.0, MR - x - 170.0);
            p.left(x, y, S(st.title, size, INK), &s.name);
            for (i, l) in contact.iter().chain(&reach).enumerate() {
                p.right(MR, TOP - 6.0 + i as f32 * 11.5, S(F::Serif, 9.0, MUTED), l);
                y = y.max(TOP - 6.0 + i as f32 * 11.5);
            }
            let y = y.max(TOP + 24.0) + 12.0;
            p.rule(ML, MR, y, 0.5, INK);
            p.y = y + 30.0;
        }
        Template::Plain => {
            let mut y = TOP;
            if let Some((w, h)) = logo {
                let (w, h) = fit(w, h, 150.0, 42.0);
                p.op(Op::Logo(MR - w, TOP - 14.0, w, h));
            }
            p.left(ML, y, S(st.strong, 12.0, INK), &s.name);
            for l in contact.iter().chain(&reach) {
                y += 12.0;
                p.left(ML, y, S(F::Sans, 9.0, MUTED), l);
            }
            p.y = y.max(TOP + 34.0) + 42.0;
        }
    }
}

fn fit_size(f: F, s: &str, size: f32, max: f32) -> f32 {
    let w = text::width(f, size, s);
    if w > max {
        (size * max / w).max(9.0)
    } else {
        size
    }
}

/// Addressee on the left, document facts on the right, then title and greeting.
fn opening(p: &mut Page, r: &Render, st: &Style) {
    let (d, l) = (r.doc, st.lang);
    let y0 = p.y;
    let half = (MR - ML) * 0.52;
    let from = [
        d.seller.name.as_str(),
        &d.seller.address.line1,
        &format!("{} {}", d.seller.address.postcode, d.seller.address.city),
    ]
    .iter()
    .map(|s| s.trim())
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    // The return line shows through a window envelope above the address.
    let from = wrap(st.body, 7.0, &from, half)
        .into_iter()
        .next()
        .unwrap_or_default();
    p.left(ML, y0, S(st.body, 7.0, MUTED), &from);
    p.y = y0 + 16.0;
    p.paragraph(ML, half, S(st.strong, 11.0, INK), 14.0, &d.buyer.name);
    if !d.buyer.contact_name.trim().is_empty() {
        p.paragraph(ML, half, S(st.body, 10.5, INK), 13.5, &d.buyer.contact_name);
    }
    for a in address_lines(&d.buyer.address, &d.seller.address.country) {
        p.paragraph(ML, half, S(st.body, 10.5, INK), 13.5, &a);
    }
    let left_end = p.y;

    let quote = d.kind == DocKind::Quote;
    let date = |s: &str| {
        if s.is_empty() {
            String::new()
        } else {
            wording::date(s, l)
        }
    };
    let period = match (d.period_start.is_empty(), d.period_end.is_empty()) {
        (true, true) => String::new(),
        _ => format!("{} – {}", date(&d.period_start), date(&d.period_end)),
    };
    let number = if d.number.is_empty() {
        w(W::Draft, l).to_owned()
    } else {
        d.number.clone()
    };
    let facts = [
        (w(W::Number, l), number),
        (w(W::Date, l), date(&d.issue_date)),
        (
            w(if quote { W::ValidUntil } else { W::Due }, l),
            if d.kind == DocKind::CreditNote {
                String::new()
            } else {
                date(&d.due_date)
            },
        ),
        (w(W::Delivered, l), date(&d.delivery_date)),
        (w(W::Period, l), period),
        (w(W::YourReference, l), d.buyer_reference.clone()),
        (w(W::Order, l), d.order_reference.clone()),
        (w(W::Contract, l), d.contract_reference.clone()),
        (w(W::VatId, l), d.buyer.vat_id.clone()),
    ];
    let fx = ML + half + 22.0;
    let mut y = y0;
    for (k, v) in facts.iter().filter(|(_, v)| !v.trim().is_empty()) {
        p.left(fx, y, S(st.label, 9.5, MUTED), k);
        let lw = text::width(st.label, 9.5, k) + 12.0;
        let lines = wrap(st.body, 10.0, v, MR - fx - lw);
        for (i, line) in lines.iter().enumerate() {
            p.right(MR, y, S(st.body, 10.0, INK), line);
            if i + 1 < lines.len() {
                y += 12.5;
            }
        }
        if d.template == Template::Ledger {
            p.rule(fx, MR, y + 4.2, 0.35, HAIR);
        }
        y += 15.5;
    }
    p.y = left_end.max(y) + 26.0;
    let title = wording::title(d.kind, l);
    let accent = if d.template == Template::Ledger {
        INK
    } else {
        st.accent
    };
    p.left(ML, p.y, S(st.title, 20.0, accent), title);
    if r.draft {
        p.right(MR, p.y, S(st.label, 12.0, st.accent), w(W::Draft, l));
    }
    p.y += 18.0;
    if !d.preceding.is_empty() {
        let refs = d
            .preceding
            .iter()
            .map(|x| {
                if x.date.is_empty() {
                    x.number.clone()
                } else {
                    format!("{} ({})", x.number, date(&x.date))
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        p.paragraph(
            ML,
            MR - ML,
            S(st.body, 10.0, MUTED),
            13.0,
            &format!("{} {refs}", w(W::Refers, l)),
        );
        p.y += 3.0;
    }
    if !d.intro.trim().is_empty() {
        p.y += 2.0;
        p.paragraph(ML, (MR - ML) * 0.86, S(st.body, 10.5, INK), 14.0, &d.intro);
        p.y += 4.0;
    }
    p.y += 10.0;
}

struct Cols {
    qty: f32,
    price: f32,
    vat: f32,
    text: f32,
}

const COLS: Cols = Cols {
    qty: MR - 196.0,
    price: MR - 118.0,
    vat: MR - 78.0,
    text: 216.0,
};

fn amount_edge(ledger: bool) -> f32 {
    if ledger { MR - 5.0 } else { MR }
}

fn head(p: &mut Page, st: &Style, ledger: bool, currency: &str) {
    let l = st.lang;
    let s = S(st.label, 9.5, if ledger { INK } else { MUTED });
    if ledger {
        p.rule(ML, MR, p.y - 12.0, 0.9, INK);
    }
    p.left(
        ML + if ledger { 6.0 } else { 0.0 },
        p.y,
        s,
        w(W::Description, l),
    );
    p.right(COLS.qty, p.y, s, w(W::Quantity, l));
    p.right(COLS.price, p.y, s, w(W::Price, l));
    p.right(COLS.vat, p.y, s, w(W::Vat, l));
    p.right(
        amount_edge(ledger),
        p.y,
        s,
        &format!("{} {currency}", w(W::Amount, l)),
    );
    p.y += 6.0;
    p.rule(ML, MR, p.y, if ledger { 0.4 } else { 0.7 }, INK);
    p.y += 15.0;
}

fn next_page(p: &mut Page, d: &Document, st: &Style) {
    p.ops.push(vec![]);
    p.y = TOP;
    let title = format!("{} {}", wording::title(d.kind, st.lang), d.number);
    p.left(ML, p.y, S(st.body, 9.5, MUTED), title.trim());
    p.right(MR, p.y, S(st.body, 9.5, MUTED), &d.seller.name);
    p.y += 32.0;
}

fn table(p: &mut Page, d: &Document, t: &Totals, st: &Style) {
    let l = st.lang;
    let ledger = d.template == Template::Ledger;
    let mut top = p.y - 12.0;
    head(p, st, ledger, &d.currency);
    let bars = |p: &mut Page, top: f32, end: f32| {
        if ledger {
            for x in [
                COLS.qty - 50.0,
                COLS.qty + 8.0,
                COLS.price + 7.0,
                COLS.vat + 7.0,
            ] {
                p.rule(x, x + 0.35, top, end - top, HAIR);
            }
            // The red margin of an account book.
            p.rule(COLS.vat + 8.6, COLS.vat + 8.95, top, end - top, st.accent);
            p.rule(ML, MR, end, 0.9, INK);
        }
    };
    let inset = if ledger { 6.0 } else { 0.0 };
    for (line, sum) in d.lines.iter().zip(&t.lines) {
        let max = COLS.text - inset;
        let name = wrap(st.body, 10.5, &line.name, max);
        let more = wrap(st.body, 9.0, &line.description, max);
        let extra = if sum.discount.0.is_zero() { 0.0 } else { 12.0 };
        let h = name.len().max(1) as f32 * 13.5 + more.len() as f32 * 11.5 + extra;
        // Long descriptions may flow; ordinary rows stay together.
        if p.y + h.min(120.0) > FOOT - 16.0 {
            let end = p.y - 8.0;
            bars(p, top, end);
            next_page(p, d, st);
            top = p.y - 12.0;
            head(p, st, ledger, &d.currency);
        }
        let y = p.y;
        let one = line.quantity.0.normalize() == Decimal::ONE;
        let qty = format!(
            "{} {}",
            money::format_min(line.quantity.0, 0, l),
            wording::unit(&line.unit, l, one)
        );
        let num = S(st.body, 10.5, INK);
        p.right(COLS.qty, y, num, &qty);
        p.right(
            COLS.price,
            y,
            num,
            &money::format_min(line.unit_price.0, 2, l),
        );
        let rate = match sum.category {
            VatCategory::S | VatCategory::Z => {
                format!("{}\u{a0}%", money::format_min(sum.rate.0, 0, l))
            }
            _ => "–".into(),
        };
        p.right(COLS.vat, y, S(st.body, 10.5, MUTED), &rate);
        p.right(amount_edge(ledger), y, num, &money::format(sum.net.0, 2, l));
        let flow = |p: &mut Page, lines: Vec<String>, s: S, lead: f32, top: &mut f32| {
            for t in lines {
                if p.y > FOOT - 8.0 {
                    let end = p.y - 8.0;
                    bars(p, *top, end);
                    next_page(p, d, st);
                    *top = p.y - 12.0;
                    head(p, st, ledger, &d.currency);
                }
                p.left(ML + inset, p.y, s, &t);
                p.y += lead;
            }
        };
        flow(p, name, S(st.body, 10.5, INK), 13.5, &mut top);
        if p.y < y + 13.5 {
            p.y = y + 13.5;
        }
        p.y -= 1.0;
        flow(p, more, S(st.body, 9.0, MUTED), 11.5, &mut top);
        if extra > 0.0 {
            let text = format!(
                "{} {}\u{a0}% (\u{2212}{})",
                w(W::Discount, l),
                money::format_min(line.discount_percent.0, 0, l),
                money::format(sum.discount.0, 2, l)
            );
            p.left(ML + inset, p.y, S(st.label, 9.0, MUTED), &text);
            p.y += 12.0;
        }
        p.y -= 3.5;
        if !ledger {
            p.rule(ML, MR, p.y, 0.35, HAIR);
        } else {
            p.rule(ML, MR, p.y, 0.3, HAIR);
        }
        p.y += 15.0;
    }
    let end = p.y - 15.0;
    bars(p, top, end);
    p.y = end + 20.0;
}

fn sums(p: &mut Page, r: &Render, t: &Totals, st: &Style) {
    let (d, l) = (r.doc, st.lang);
    let mut rows: Vec<(String, String)> = vec![];
    let m = |x: Decimal| money::format(x, 2, l);
    if !t.discount.0.is_zero() {
        rows.push((w(W::Subtotal, l).into(), m(t.line_total.0)));
        let label = if d.discount_percent.0 > Decimal::ZERO {
            format!(
                "{} {}\u{a0}%",
                w(W::Discount, l),
                money::format_min(d.discount_percent.0, 0, l)
            )
        } else {
            w(W::Discount, l).into()
        };
        rows.push((label, m(-t.discount.0)));
    }
    let has_vat = t
        .groups
        .iter()
        .any(|g| matches!(g.category, VatCategory::S | VatCategory::Z));
    if has_vat || t.groups.len() > 1 {
        rows.push((w(W::Net, l).into(), m(t.net.0)));
    }
    for g in &t.groups {
        match g.category {
            VatCategory::S | VatCategory::Z => rows.push((
                format!(
                    "{} {}\u{a0}% {} {}",
                    w(W::Vat, l),
                    money::format_min(g.rate.0, 0, l),
                    w(W::VatOn, l),
                    m(g.taxable.0)
                ),
                m(g.tax.0),
            )),
            _ if t.groups.len() > 1 => {
                rows.push((
                    format!(
                        "{} 0\u{a0}% {} {}",
                        w(W::Vat, l),
                        w(W::VatOn, l),
                        m(g.taxable.0)
                    ),
                    m(g.tax.0),
                ));
            }
            _ => {}
        }
    }
    let foreign = d.currency != d.home_currency && has_vat;
    let need = rows.len() as f32 * 15.0 + 60.0 + if foreign { 14.0 } else { 0.0 };
    if p.y + need > FOOT {
        next_page(p, d, st);
    }
    let x = MR - 226.0;
    let edge = amount_edge(d.template == Template::Ledger);
    for (k, v) in rows {
        p.left(x, p.y, S(st.body, 10.0, MUTED), &k);
        p.right(edge, p.y, S(st.body, 10.5, INK), &v);
        p.y += 15.0;
    }
    p.y += 1.0;
    p.rule(x, MR, p.y - 9.0, 0.5, INK);
    p.y += 10.0;
    let label = match d.kind {
        DocKind::CreditNote => w(W::CreditTotal, l),
        DocKind::Quote => w(W::Total, l),
        _ => w(W::TotalDue, l),
    };
    p.left(x, p.y, S(st.strong, 12.0, INK), label);
    let total = money_text(t.gross.0, &d.currency, l);
    let size = fit_size(
        st.strong,
        &total,
        15.0,
        226.0 - text::width(st.strong, 12.0, label) - 14.0,
    );
    p.right(edge, p.y, S(st.strong, size, st.accent), &total);
    // The double rule an accountant draws under a final sum.
    let wd = text::width(st.strong, size, &total);
    p.rule(edge - wd, edge, p.y + 4.6, 0.6, st.accent);
    p.rule(edge - wd, edge, p.y + 6.8, 0.6, st.accent);
    p.y += 20.0;
    if foreign {
        let text = format!(
            "{} {}: {} (1 {} = {} {})",
            w(W::HomeVat, l),
            d.home_currency,
            money::format(t.home_tax.0, 2, l),
            d.currency,
            money::format_min(d.fx_rate.0, 2, l),
            d.home_currency
        );
        p.right(edge, p.y + 2.0, S(st.body, 9.0, MUTED), &text);
        p.y += 14.0;
    }
    p.y += 12.0;
}

fn closing(p: &mut Page, r: &Render, t: &Totals, st: &Style) {
    let (d, l) = (r.doc, st.lang);
    let body = S(st.body, 10.5, INK);
    let exempt = t
        .groups
        .iter()
        .any(|g| !matches!(g.category, VatCategory::S | VatCategory::Z));
    let mut blocks: Vec<(String, S)> = vec![];
    if exempt {
        blocks.push((wording::reason(d), S(st.strong, 10.0, INK)));
    }
    let mut terms = d.payment_terms.trim().to_owned();
    if d.skonto_days > 0 && d.skonto_percent.0 > Decimal::ZERO && d.kind != DocKind::CreditNote {
        let s = format!(
            "{}\u{a0}% {} {} {}.",
            money::format_min(d.skonto_percent.0, 0, l),
            w(W::Skonto, l),
            d.skonto_days,
            wording::days(l)
        );
        terms = if terms.is_empty() {
            s
        } else {
            format!("{terms}\n{s}")
        };
    }
    if !terms.is_empty() {
        blocks.push((terms, body));
    }
    if !d.notes.trim().is_empty() {
        blocks.push((d.notes.clone(), body));
    }
    for (t, s) in blocks {
        for line in wrap(s.0, s.1, &t, MR - ML) {
            if p.y > FOOT - 6.0 {
                next_page(p, d, st);
            }
            p.left(ML, p.y, s, &line);
            p.y += 14.0;
        }
        p.y += 7.0;
    }

    let owed = matches!(d.kind, DocKind::Invoice | DocKind::Deposit);
    let account = iban::clean(&d.bank.iban);
    if !owed || account.is_empty() {
        return;
    }
    let code = if d.show_epc && !r.draft {
        epc::payload(d, r.open.unwrap_or(t.gross.0))
            .ok()
            .and_then(|s| epc::matrix(&s))
    } else {
        None
    };
    let side = 78.0;
    if p.y + side + 10.0 > FOOT {
        next_page(p, d, st);
    }
    p.y += 4.0;
    let y0 = p.y;
    let mut x = ML;
    if let Some((n, bits)) = code {
        p.op(Op::Code(ML, y0 - 9.0, side, n, bits));
        p.left(
            ML,
            y0 + side + 1.0,
            S(st.label, 8.0, MUTED),
            w(W::ScanToPay, l),
        );
        x += side + 18.0;
    }
    let holder = if d.bank.account_name.trim().is_empty() {
        &d.seller.name
    } else {
        &d.bank.account_name
    };
    let rows = [
        (w(W::Account, l), holder.trim().to_owned()),
        ("IBAN", iban::pretty(&account)),
        ("BIC", iban::clean(&d.bank.bic)),
        (w(W::Bank, l), d.bank.bank_name.trim().to_owned()),
        (w(W::Number, l), d.number.clone()),
    ];
    let mut y = y0;
    for (k, v) in rows.iter().filter(|(_, v)| !v.is_empty()) {
        p.left(x, y, S(st.label, 9.5, MUTED), k);
        p.left(x + 58.0, y, S(st.body, 10.5, INK), v);
        y += 14.5;
    }
    p.y = y.max(y0 + side + 10.0);
}

fn footer(p: &mut Page, r: &Render, st: &Style, i: usize, n: usize) {
    let (d, l) = (r.doc, st.lang);
    let s = &d.seller;
    let mut parts = vec![s.name.trim().to_owned()];
    for (k, v) in [
        (W::Registration, &s.registration_id),
        (W::TaxNumber, &s.tax_number),
        (W::VatId, &s.vat_id),
    ] {
        if !v.trim().is_empty() {
            parts.push(format!("{} {}", w(k, l), v.trim()));
        }
    }
    let keep = p.ops.len();
    // Footers go onto an existing page, so swap it to the end while drawing.
    p.ops.swap(i, keep - 1);
    let mut y = FOOT + 30.0;
    p.rule(
        ML,
        MR,
        y - 13.0,
        0.4,
        if d.template == Template::Ledger {
            INK
        } else {
            HAIR
        },
    );
    for line in wrap(st.body, 8.5, &parts.join("  ·  "), MR - ML - 90.0)
        .into_iter()
        .take(3)
    {
        p.left(ML, y, S(st.body, 8.5, MUTED), &line);
        y += 11.0;
    }
    if n > 1 {
        let text = format!("{} {} {} {n}", w(W::Page, l), i + 1, w(W::Of, l));
        p.right(MR, FOOT + 30.0, S(st.body, 8.5, MUTED), &text);
    }
    p.ops.swap(i, keep - 1);
}

fn fill(c: Rgb) -> Option<Fill> {
    Some(Fill {
        paint: rgb::Color::new(c.0, c.1, c.2).into(),
        ..Fill::default()
    })
}

fn draw(r: &Render, pages: Vec<Vec<Op>>, logo: Option<Image>) -> Result<Vec<u8>, String> {
    hybrid::finish(paint(pages, logo)?, r)
}

pub(super) fn paint(pages: Vec<Vec<Op>>, logo: Option<Image>) -> Result<krilla::Document, String> {
    let mut out = hybrid::document()?;
    for ops in pages {
        let size = PageSettings::from_wh(PW, PH).ok_or("The page size is invalid.")?;
        let mut page = out.start_page_with(size);
        let mut s = page.surface();
        for op in ops {
            match op {
                Op::Text(mut x, y, size, c, g) => {
                    s.set_fill(fill(c));
                    for run in g.runs {
                        let Some(sub) = text::subsets(g.font).get(run.sub) else {
                            continue;
                        };
                        s.draw_glyphs(
                            Point::from_xy(x, y),
                            &run.glyphs,
                            sub.font.clone(),
                            &run.text,
                            size,
                            false,
                        );
                        x += run.width * size;
                    }
                }
                Op::Rect(x, y, w, h, c) => {
                    let mut b = PathBuilder::new();
                    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
                        b.push_rect(rect);
                    }
                    if let Some(path) = b.finish() {
                        s.set_fill(fill(c));
                        s.draw_path(&path);
                    }
                }
                Op::Logo(x, y, w, h) => {
                    if let (Some(img), Some(size)) = (&logo, Size::from_wh(w, h)) {
                        s.push_transform(&Transform::from_translate(x, y));
                        s.draw_image(img.clone(), size);
                        s.pop();
                    }
                }
                Op::Code(x, y, side, n, bits) => {
                    let m = side / n as f32;
                    let mut b = PathBuilder::new();
                    for (i, _) in bits.iter().enumerate().filter(|(_, on)| **on) {
                        let (cx, cy) = ((i % n) as f32, (i / n) as f32);
                        if let Some(rect) = Rect::from_xywh(x + cx * m, y + cy * m, m, m) {
                            b.push_rect(rect);
                        }
                    }
                    if let Some(path) = b.finish() {
                        s.set_fill(fill((0, 0, 0)));
                        s.draw_path(&path);
                    }
                }
            }
        }
        s.finish();
        page.finish();
    }
    Ok(out)
}
