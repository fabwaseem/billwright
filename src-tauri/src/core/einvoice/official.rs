// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Cross-check against the test cases CEN and KoSIT publish with their rules.
//!
//! The files are EUPL/Apache licensed text and are not part of this project. Fetch them with
//! `scripts/fetch-official-cases.sh`; without them these tests say so and pass.

use super::rules::{self, validate};
use super::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn root(sub: &str) -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../.fixtures/official")
        .join(sub);
    if p.is_dir() {
        Some(p)
    } else {
        eprintln!("official cases not present: {}", p.display());
        None
    }
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("xml")))
        .collect();
    v.sort();
    v
}

fn implemented(rule: &str) -> bool {
    rules::CORE_RULES.contains(&rule)
        || rules::XR_RULES.contains(&rule)
        || rules::EXTRA_CATEGORY_RULES.contains(&rule)
        || rule.rsplit_once('-').is_some_and(|(p, n)| {
            [
                "BR-S", "BR-Z", "BR-E", "BR-AE", "BR-IC", "BR-G", "BR-O", "BR-IG", "BR-IP",
            ]
            .contains(&p)
                && rules::CATEGORY_RULES.contains(&n)
        })
}

/// Where the official set reports one mistake under two numbers, Billwright reports it once.
fn equivalents(rule: &str) -> &'static [&'static str] {
    match rule {
        "BR-50" => &["BR-61"],
        "BR-CL-17" => &["BR-CL-18"],
        "BR-CL-18" => &["BR-CL-17"],
        "BR-S-09" | "BR-IG-09" | "BR-IP-09" => &["BR-CO-17"],
        "PEPPOL-EN16931-R120" => &["BR-22", "BR-24", "BR-26"],
        _ => &[],
    }
}

#[derive(Default)]
struct Tally {
    german: bool,
    ok: u32,
    skipped: BTreeMap<String, u32>,
    wrong: Vec<String>,
}

impl Tally {
    fn check(&mut self, xml: &str, rule: &str, should_fail: bool, whence: &str) {
        if !implemented(rule) {
            *self.skipped.entry(rule.into()).or_default() += 1;
            return;
        }
        match read::parse(xml) {
            Ok(e) => {
                let same = equivalents(rule);
                let hit = validate(&e, self.german)
                    .findings
                    .iter()
                    .any(|f| f.rule == rule || same.contains(&f.rule.as_str()));
                if hit == should_fail {
                    self.ok += 1;
                } else {
                    self.wrong
                        .push(format!("{whence}: {rule} expected fail={should_fail}"));
                }
            }
            Err(m) => self.wrong.push(format!("{whence}: {m}")),
        }
    }
    fn report(&self, name: &str) {
        println!(
            "{name}: {} agree, {} differ, not implemented {:?}",
            self.ok,
            self.wrong.len(),
            self.skipped
        );
        for w in &self.wrong {
            println!("  {w}");
        }
    }
}

#[test]
fn published_examples_have_no_errors() {
    let mut bad = vec![];
    let mut n = 0;
    for dir in ["cen/cii/examples", "cen/ubl/examples"] {
        let Some(d) = root(dir) else { return };
        for f in files(&d) {
            let text = std::fs::read_to_string(&f).unwrap();
            let e = match read::parse(&text) {
                Ok(e) => e,
                Err(m) => {
                    bad.push(format!("{}: {m}", f.display()));
                    continue;
                }
            };
            n += 1;
            for x in validate(&e, false)
                .findings
                .iter()
                .filter(|x| x.severity == rules::Severity::Error)
            {
                bad.push(format!(
                    "{}: {} {} {:?}",
                    f.file_name().unwrap().display(),
                    x.rule,
                    x.problem,
                    x.line
                ));
            }
        }
    }
    println!("{n} examples");
    for b in &bad {
        println!("  {b}");
    }
    assert!(bad.is_empty());
}

#[test]
fn cen_unit_cases_agree() {
    let mut t = Tally::default();
    for dir in ["cen/test/Invoice-unit-UBL", "cen/test/CreditNote-unit-UBL"] {
        let Some(d) = root(dir) else { return };
        for f in files(&d) {
            let text = std::fs::read_to_string(&f).unwrap();
            let doc = roxmltree::Document::parse(&text).unwrap();
            for case in doc.descendants().filter(|n| n.tag_name().name() == "test") {
                let Some(inv) = case
                    .children()
                    .find(|c| matches!(c.tag_name().name(), "Invoice" | "CreditNote"))
                else {
                    continue;
                };
                let xml = &text[inv.range()];
                let at = format!(
                    "{} #{}",
                    f.file_name().unwrap().display(),
                    case.attribute("number").unwrap_or("?")
                );
                for a in case
                    .children()
                    .filter(|c| c.tag_name().name() == "assert")
                    .flat_map(|a| a.children())
                {
                    let rule = a.text().unwrap_or("").trim();
                    match a.tag_name().name() {
                        "success" => t.check(xml, rule, false, &at),
                        "error" | "warning" => t.check(xml, rule, true, &at),
                        _ => {}
                    }
                }
            }
        }
    }
    t.report("CEN");
    assert!(t.wrong.is_empty());
}

fn attr<'a>(pi: &'a str, name: &str) -> Option<&'a str> {
    let i = pi.find(&format!("{name}=\""))? + name.len() + 2;
    pi[i..].split('"').next()
}

/// KoSIT marks the element after a processing instruction as the thing to change.
#[test]
fn kosit_cases_agree() {
    let mut t = Tally {
        german: true,
        ..Tally::default()
    };
    for dir in ["cii", "ubl-inv", "ubl-cn"] {
        let Some(d) = root(&format!("xr/test/instances/{dir}")) else {
            return;
        };
        for f in files(&d) {
            let text = std::fs::read_to_string(&f).unwrap();
            let doc = roxmltree::Document::parse(&text).unwrap();
            for pi in doc
                .descendants()
                .filter(|n| n.pi().is_some_and(|p| p.target == "xmute"))
            {
                let body = pi.pi().and_then(|p| p.value).unwrap_or("");
                let Some(target) = pi.next_siblings().skip(1).find(|n| n.is_element()) else {
                    continue;
                };
                let r = target.range();
                let cut = |with: &str| format!("{}{with}{}", &text[..r.start], &text[r.end..]);
                let variants: Vec<String> = match attr(body, "mutator").unwrap_or("") {
                    "identity" => vec![text.clone()],
                    "remove" => vec![cut("")],
                    "empty" => {
                        let name = text[r.start + 1..]
                            .split([' ', '>', '/', '\n'])
                            .next()
                            .unwrap();
                        vec![cut(&format!("<{name}/>"))]
                    }
                    "code" => {
                        let sep = attr(body, "separator").unwrap_or(",");
                        let open = r.start + text[r.start..r.end].find('>').unwrap() + 1;
                        attr(body, "values")
                            .unwrap_or("")
                            .split(sep)
                            .map(|v| match attr(body, "attribute") {
                                None => {
                                    let close = r.start + text[r.start..r.end].rfind("</").unwrap();
                                    format!("{}{}{}", &text[..open], v.trim(), &text[close..])
                                }
                                Some(a) => {
                                    let from = r.start
                                        + text[r.start..open].find(&format!("{a}=\"")).unwrap()
                                        + a.len()
                                        + 2;
                                    let to = from + text[from..].find('"').unwrap();
                                    format!("{}{}{}", &text[..from], v.trim(), &text[to..])
                                }
                            })
                            .collect()
                    }
                    _ => continue,
                };
                for (key, fail) in [("schematron-invalid", true), ("schematron-valid", false)] {
                    for rule in attr(body, key)
                        .unwrap_or("")
                        .split([',', ' '])
                        .filter(|s| !s.is_empty())
                    {
                        let rule = rule.rsplit(':').next().unwrap();
                        for (i, xml) in variants.iter().enumerate() {
                            t.check(
                                xml,
                                rule,
                                fail,
                                &format!(
                                    "{} {} v{i}",
                                    f.file_name().unwrap().display(),
                                    attr(body, "id").unwrap_or("")
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
    t.report("KoSIT");
    assert!(t.wrong.is_empty());
}
