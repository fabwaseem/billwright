// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! A plain ruled record for the files of a business: titles, tables, sums. Set in the
//! same hand as the invoices, as PDF/A-3b so that it can be kept.

use super::layout::{FOOT, HAIR, INK, ML, MR, MUTED, PH, Page, S, TOP, paint};
use super::text::{F, width, wrap};
use krilla::metadata::{DateTime, Metadata};

pub struct Section {
    pub title: String,
    pub intro: String,
    /// Title, share of the width, right-aligned.
    pub head: Vec<(&'static str, f32, bool)>,
    pub rows: Vec<Vec<String>>,
    /// Closing row under a single and over a double rule.
    pub sum: Option<Vec<String>>,
}

pub struct Record {
    pub who: String,
    pub title: String,
    pub line: String,
    pub sections: Vec<Section>,
    pub created: (u16, u8, u8, u8, u8, u8),
}

const SIZE: f32 = 9.5;
const LEAD: f32 = 12.0;

fn next(p: &mut Page) {
    p.ops.push(vec![]);
    p.y = TOP + 6.0;
}

/// Cut to one line. The tables hold names, and a name is known by how it starts.
fn fit(f: F, s: &str, max: f32) -> String {
    if width(f, SIZE, s) <= max {
        return s.to_owned();
    }
    let mut c: Vec<char> = s.chars().collect();
    while !c.is_empty() && width(f, SIZE, &format!("{}…", c.iter().collect::<String>())) > max {
        c.pop();
    }
    format!("{}…", c.iter().collect::<String>().trim_end())
}

fn row(
    p: &mut Page,
    head: &[(&'static str, f32, bool)],
    cells: &[String],
    font: F,
    colour: (u8, u8, u8),
) {
    let gap = 10.0;
    let room = MR - ML - gap * (head.len().saturating_sub(1)) as f32;
    let whole: f32 = head.iter().map(|h| h.1).sum();
    let mut x = ML;
    let y = p.y;
    for (h, c) in head.iter().zip(cells) {
        let w = room * h.1 / whole;
        let t = fit(font, c, w);
        if h.2 {
            p.right(x + w, y, S(font, SIZE, colour), &t);
        } else {
            p.left(x, y, S(font, SIZE, colour), &t);
        }
        x += w + gap;
    }
}

pub fn record(r: &Record) -> Result<Vec<u8>, String> {
    let mut p = Page {
        ops: vec![vec![]],
        y: TOP,
    };
    p.left(ML, TOP, S(F::Semi, 11.0, INK), &r.who);
    p.y = TOP + 34.0;
    let y = p.y;
    p.left(ML, y, S(F::Display, 21.0, INK), &r.title);
    p.y += 18.0;
    p.paragraph(ML, MR - ML, S(F::Serif, 10.0, MUTED), 13.0, &r.line);
    for s in &r.sections {
        // A heading never stands alone at the foot of a page.
        if p.y + 90.0 > FOOT {
            next(&mut p);
        } else {
            p.y += 22.0;
        }
        let y = p.y;
        p.left(ML, y, S(F::Semi, 12.0, INK), &s.title);
        p.y += 15.0;
        if !s.intro.is_empty() {
            for l in wrap(F::Serif, SIZE, &s.intro, MR - ML) {
                let y = p.y;
                p.left(ML, y, S(F::Serif, SIZE, MUTED), &l);
                p.y += LEAD;
            }
            p.y += 3.0;
        }
        let titles = |p: &mut Page| {
            let t: Vec<String> = s.head.iter().map(|h| h.0.to_owned()).collect();
            row(p, &s.head, &t, F::Italic, MUTED);
            let y = p.y + 4.5;
            p.rule(ML, MR, y, 0.7, INK);
            p.y += 17.0;
        };
        if s.head.is_empty() {
            continue;
        }
        titles(&mut p);
        for cells in &s.rows {
            if p.y > FOOT + 30.0 {
                next(&mut p);
                titles(&mut p);
            }
            row(&mut p, &s.head, cells, F::Serif, INK);
            let y = p.y + 4.5;
            p.rule(ML, MR, y, 0.35, HAIR);
            p.y += 15.5;
        }
        if let Some(sum) = &s.sum {
            let y = p.y - 11.0;
            p.rule(ML, MR, y, 0.7, INK);
            p.y += 1.5;
            row(&mut p, &s.head, sum, F::Semi, INK);
            let y = p.y + 4.5;
            p.rule(ML, MR, y, 0.6, INK);
            p.rule(ML, MR, y + 1.9, 0.6, INK);
            p.y += 12.0;
        }
    }
    let pages = p.ops.len();
    for (i, ops) in p.ops.iter_mut().enumerate() {
        let foot = PH - 34.0;
        let page = std::mem::take(ops);
        let mut one = Page {
            ops: vec![page],
            y: foot,
        };
        one.left(
            ML,
            foot,
            S(F::Serif, 8.5, MUTED),
            &format!("{} · {}", r.who, r.title),
        );
        one.right(
            MR,
            foot,
            S(F::Serif, 8.5, MUTED),
            &format!("{} / {pages}", i + 1),
        );
        *ops = one.ops.pop().unwrap_or_default();
    }
    let mut out = paint(p.ops, None)?;
    let (y, mo, d, h, mi, s) = r.created;
    out.set_metadata(
        Metadata::new()
            .title(format!("{} {}", r.who, r.title))
            .authors(vec![r.who.clone()])
            .creator("Billwright".into())
            .producer("Billwright (krilla)".into())
            .language("en".into())
            .creation_date(
                DateTime::new(y)
                    .month(mo)
                    .day(d)
                    .hour(h)
                    .minute(mi)
                    .second(s)
                    .utc_offset_hour(0)
                    .utc_offset_minute(0),
            ),
    );
    out.finish()
        .map_err(|_| "The record could not be written.".into())
}
