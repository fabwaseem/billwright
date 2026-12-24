// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::*;
use crate::core::doc::{tests::d, tests::line, *};
use crate::core::einvoice::{self, Profile, Syntax, from_document, read as xml_read, rules};
use std::path::Path;

fn hybrid(doc: &Document, level: Level) -> Vec<u8> {
    with_logo(doc, level, None)
}

fn with_logo(doc: &Document, level: Level, logo: Option<Vec<u8>>) -> Vec<u8> {
    let profile = if level == Level::Xrechnung {
        Profile::Xrechnung
    } else {
        Profile::En16931
    };
    let xml = einvoice::cii::write(&from_document(doc, profile, Syntax::Cii));
    render(&Render {
        doc,
        look: &Look {
            accent: "#6B1E28".into(),
            logo,
        },
        open: None,
        draft: false,
        attachment: Some(Attachment { level, xml }),
        created: (2026, 11, 3, 9, 30, 0),
    })
    .unwrap()
}

fn sample() -> Document {
    crate::core::einvoice::tests::sample()
}

/// Structural PDF/A-3 and Factur-X checks that need no outside tool.
fn check_structure(pdf: &[u8], level: Level) {
    assert!(pdf.starts_with(b"%PDF-1."));
    let second = pdf.iter().position(|b| *b == b'\n').unwrap() + 1;
    assert_eq!(pdf[second], b'%');
    assert!(
        pdf[second + 1..second + 5].iter().all(|b| *b > 127),
        "binary marker"
    );
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    assert!(doc.trailer.get(b"ID").is_ok(), "file identifier");
    assert!(doc.trailer.get(b"Encrypt").is_err());
    let cat = doc.catalog().unwrap();
    assert!(cat.get(b"OutputIntents").is_ok() && cat.get(b"AF").is_ok());
    let id = cat.get(b"Metadata").unwrap().as_reference().unwrap();
    let meta = doc.get_object(id).unwrap().as_stream().unwrap();
    assert!(meta.dict.get(b"Filter").is_err());
    let xmp = std::str::from_utf8(&meta.content).unwrap();
    let start = xmp.find("<x:xmpmeta").unwrap();
    let end = xmp.find("</x:xmpmeta>").unwrap() + 12;
    let tree = roxmltree::Document::parse(&xmp[start..end]).unwrap();
    let get = |n: &str| {
        tree.descendants()
            .find(|x| x.tag_name().name() == n)
            .and_then(|x| x.text().map(str::to_owned))
            .or_else(|| {
                tree.descendants()
                    .flat_map(|x| x.attributes())
                    .find(|a| a.name() == n)
                    .map(|a| a.value().into())
            })
    };
    assert_eq!(get("part").as_deref(), Some("3"));
    assert_eq!(get("conformance").as_deref(), Some("B"));
    assert_eq!(get("ConformanceLevel").as_deref(), Some(level.name()));
    assert_eq!(get("DocumentFileName").as_deref(), Some(level.file_name()));
    assert_eq!(get("DocumentType").as_deref(), Some("INVOICE"));
    assert_eq!(get("Version").as_deref(), Some("1.0"));
    let named = |n: &str| {
        tree.descendants()
            .filter(|x| x.tag_name().name() == n)
            .count()
    };
    assert_eq!(named("schemas"), 1, "one list of extension schemas");
    assert!(
        tree.descendants()
            .any(|x| x.tag_name().name() == "namespaceURI"
                && x.text() == Some("urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#"))
    );
    let mut fonts = 0;
    for o in doc.objects.values() {
        let Ok(x) = o.as_dict() else { continue };
        if x.get(b"Type")
            .and_then(|t| t.as_name())
            .is_ok_and(|n| n == b"FontDescriptor")
        {
            fonts += 1;
            assert!(
                [b"FontFile2".as_slice(), b"FontFile3", b"FontFile"]
                    .iter()
                    .any(|k| x.get(k).is_ok()),
                "embedded font"
            );
        }
        if x.get(b"Type")
            .and_then(|t| t.as_name())
            .is_ok_and(|n| n == b"Filespec")
        {
            assert_eq!(
                x.get(b"AFRelationship").unwrap().as_name().unwrap(),
                b"Alternative"
            );
        }
        assert!(x.get(b"JS").is_err() && x.get(b"JavaScript").is_err());
    }
    assert!(fonts > 0);
}

#[test]
fn embeds_the_xml_and_gives_it_back_unchanged() {
    for level in [Level::En16931, Level::Xrechnung] {
        for template in [Template::Engraved, Template::Ledger, Template::Plain] {
            let mut x = sample();
            x.template = template;
            let pdf = hybrid(&x, level);
            check_structure(&pdf, level);
            let (name, bytes) = extract_xml(&pdf).unwrap().unwrap();
            assert_eq!(name, level.file_name());
            let e = xml_read::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
            assert_eq!(e.number.as_deref(), Some("RE-2026-0042"));
            assert!(rules::validate(&e, false).findings.is_empty());
        }
    }
}

#[test]
fn any_text_a_user_can_type_still_makes_a_valid_pdf() {
    let mut x = sample();
    x.buyer.name =
        "Ελληνική Εταιρεία · Ивановъ · Świętokrzyskie · 株式会社 · 🎻 \u{200d}\u{7}".into();
    x.intro = "A\tB\u{a0}C\r\n\n\nfi ffi – “quotes” ½ ".repeat(3);
    x.lines[0].name = "X".repeat(400);
    x.lines[0].description = "long words and more ".repeat(400);
    let pdf = hybrid(&x, Level::En16931);
    check_structure(&pdf, Level::En16931);
    assert!(page_count(pdf).unwrap() >= 3);
}

/// The app's own icon, in the kinds of picture people have.
fn logos() -> Vec<Vec<u8>> {
    use image::{DynamicImage as I, ImageFormat as F};
    let icon =
        image::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/128x128.png")).unwrap();
    let save = |i: I, f: F| {
        let mut o = std::io::Cursor::new(vec![]);
        i.write_to(&mut o, f).unwrap();
        o.into_inner()
    };
    vec![
        save(icon.clone(), F::Png),
        save(I::ImageRgba16(icon.to_rgba16()), F::Png),
        save(I::ImageLuma8(icon.to_luma8()), F::Png),
        save(I::ImageRgb8(icon.to_rgb8()), F::Jpeg),
        save(
            icon.resize(3000, 3000, image::imageops::FilterType::Nearest),
            F::Png,
        ),
    ]
}

#[test]
fn every_kind_of_logo_makes_a_valid_pdf() {
    for (i, raw) in logos().into_iter().enumerate() {
        let logo = tidy_logo(&raw).unwrap();
        assert!(image::load_from_memory(&logo).unwrap().width() <= 1200);
        for template in [Template::Engraved, Template::Ledger, Template::Plain] {
            let mut x = sample();
            x.template = template;
            let plain = hybrid(&x, Level::En16931).len();
            let pdf = with_logo(&x, Level::En16931, Some(logo.clone()));
            check_structure(&pdf, Level::En16931);
            assert!(pdf.len() > plain + 500, "logo {i} is in the file");
        }
    }
    assert!(tidy_logo(b"not a picture").is_none());
}

#[test]
fn long_invoices_paginate() {
    let mut x = sample();
    x.lines = (0..90)
        .map(|i| line("1", &format!("{i}.50"), "19"))
        .collect();
    let pdf = hybrid(&x, Level::En16931);
    let n = page_count(pdf).unwrap();
    assert!((3..=6).contains(&n), "{n}");
}

#[test]
fn garbage_is_refused() {
    assert!(extract_xml(b"nope").is_err());
    assert!(page_png(b"nope".to_vec(), 0, 1.0).is_err());
}

/// Writes PDFs, XML and pictures to `.fixtures/out` for eyes and outside validators.
#[test]
fn write_specimens() {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.fixtures/out");
    std::fs::create_dir_all(&out).unwrap();
    let mut fr = sample();
    fr.template = Template::Ledger;
    fr.language = Lang::Fr;
    let mut plain = sample();
    plain.template = Template::Plain;
    plain.language = Lang::En;
    plain.treatment = Treatment::ReverseCharge;
    let mut long = sample();
    long.lines = (0..40).map(|_| line("2", "19.90", "7")).collect();
    long.discount_percent = d("0");
    for (name, doc) in [
        ("engraved-de", sample()),
        ("ledger-fr", fr),
        ("plain-reverse", plain),
        ("long", long),
    ] {
        let pdf = hybrid(&doc, Level::En16931);
        std::fs::write(out.join(format!("{name}.pdf")), &pdf).unwrap();
        std::fs::write(
            out.join(format!("{name}.png")),
            page_png(pdf, 0, 1.6).unwrap(),
        )
        .unwrap();
    }
    let pdf = with_logo(&sample(), Level::En16931, tidy_logo(&logos()[0]));
    std::fs::write(out.join("logo-de.pdf"), pdf).unwrap();
    for syntax in [Syntax::Cii, Syntax::Ubl] {
        let e = from_document(&sample(), Profile::Xrechnung, syntax);
        let xml = if syntax == Syntax::Cii {
            einvoice::cii::write(&e)
        } else {
            einvoice::ubl::write(&e)
        };
        std::fs::write(
            out.join(format!("xrechnung-{syntax:?}.xml").to_lowercase()),
            xml,
        )
        .unwrap();
    }
}
