// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! PDF/A-3b settings, XML attachment and the Factur-X / ZUGFeRD metadata.

use super::layout::Render;
use crate::core::doc::Lang;
use crate::core::wording;
use krilla::Document;
use krilla::SerializeSettings;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::embed::{AssociationKind, EmbeddedFile, MimeType};
use krilla::metadata::{DateTime, Metadata};
use lopdf::Object;

/// Value of `fx:ConformanceLevel`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    En16931,
    Xrechnung,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Self::En16931 => "EN 16931",
            Self::Xrechnung => "XRECHNUNG",
        }
    }
    pub fn file_name(self) -> &'static str {
        match self {
            Self::En16931 => "factur-x.xml",
            Self::Xrechnung => "xrechnung.xml",
        }
    }
}

#[derive(Clone)]
pub struct Attachment {
    pub level: Level,
    pub xml: String,
}

pub fn document() -> Result<Document, String> {
    let configuration = ConfigurationBuilder::new()
        .with_archival_validator(Archival::A3_B)
        .finish()
        .map_err(|e| format!("PDF/A-3 is not available: {e:?}"))?;
    Ok(Document::new_with(SerializeSettings {
        configuration,
        ..SerializeSettings::default()
    }))
}

pub fn finish(mut out: Document, r: &Render) -> Result<Vec<u8>, String> {
    let (y, mo, d, h, mi, s) = r.created;
    let when = DateTime::new(y)
        .month(mo)
        .day(d)
        .hour(h)
        .minute(mi)
        .second(s)
        .utc_offset_hour(0)
        .utc_offset_minute(0);
    let title = format!(
        "{} {}",
        wording::title(r.doc.kind, r.doc.language),
        r.doc.number
    );
    out.set_metadata(
        Metadata::new()
            .title(title.trim().to_owned())
            .authors(vec![r.doc.seller.name.clone()])
            .creator("Billwright".into())
            .producer("Billwright (krilla)".into())
            .language(match r.doc.language {
                Lang::En => "en".into(),
                Lang::De => "de".into(),
                Lang::Fr => "fr".into(),
            })
            .creation_date(when),
    );
    if let Some(a) = &r.attachment {
        out.embed_file(EmbeddedFile {
            path: a.level.file_name().into(),
            mime_type: MimeType::new("text/xml"),
            description: Some("Factur-X/ZUGFeRD invoice data".into()),
            association_kind: AssociationKind::Alternative,
            data: a.xml.clone().into_bytes().into(),
            modification_date: Some(when),
            compress: None,
            location: None,
        })
        .ok_or("The XML could not be attached to the PDF.")?;
    }
    let bytes = out.finish().map_err(|e| {
        #[cfg(debug_assertions)]
        eprintln!("krilla: {e:?}");
        let _ = e;
        "This document could not be made into an archive PDF. If you use a logo, remove it in Settings and try again.".to_string()
    })?;
    match &r.attachment {
        Some(a) => add_schema(&bytes, a.level),
        None => Ok(bytes),
    }
}

const NS: &str = "urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#";

/// The extension schema entry PDF/A demands for non-standard properties.
fn schema() -> String {
    let property = |name: &str, about: &str| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><pdfaProperty:name>{name}</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>{about}</pdfaProperty:description></rdf:li>"
        )
    };
    format!(
        "<rdf:li rdf:parseType=\"Resource\"><pdfaSchema:schema>Factur-X PDFA Extension Schema</pdfaSchema:schema><pdfaSchema:namespaceURI>{NS}</pdfaSchema:namespaceURI><pdfaSchema:prefix>fx</pdfaSchema:prefix><pdfaSchema:property><rdf:Seq>{}{}{}{}</rdf:Seq></pdfaSchema:property></rdf:li>",
        property("DocumentFileName", "The name of the embedded XML document"),
        property(
            "DocumentType",
            "The type of the hybrid document in capital letters, e.g. INVOICE or ORDER"
        ),
        property(
            "Version",
            "The actual version of the standard applying to the embedded XML document"
        ),
        property(
            "ConformanceLevel",
            "The conformance level of the embedded XML document"
        ),
    )
}

fn properties(level: Level) -> String {
    format!(
        "<rdf:Description rdf:about=\"\" xmlns:fx=\"{NS}\"><fx:DocumentType>INVOICE</fx:DocumentType><fx:DocumentFileName>{}</fx:DocumentFileName><fx:Version>1.0</fx:Version><fx:ConformanceLevel>{}</fx:ConformanceLevel></rdf:Description>",
        level.file_name(),
        level.name(),
    )
}

/// krilla writes no custom XMP, so the finished metadata packet is extended here.
fn add_schema(pdf: &[u8], level: Level) -> Result<Vec<u8>, String> {
    let fail = |what: &str| format!("The PDF metadata could not be completed ({what}).");
    let mut doc = lopdf::Document::load_mem(pdf).map_err(|e| fail(&e.to_string()))?;
    let id = doc
        .catalog()
        .and_then(|c| c.get(b"Metadata"))
        .and_then(Object::as_reference)
        .map_err(|e| fail(&e.to_string()))?;
    let stream = doc
        .get_object_mut(id)
        .and_then(Object::as_stream_mut)
        .map_err(|e| fail(&e.to_string()))?;
    let xmp = String::from_utf8(
        stream
            .get_plain_content()
            .map_err(|e| fail(&e.to_string()))?,
    )
    .map_err(|_| fail("encoding"))?;
    // krilla already describes its own schemas. A property may appear only once in XMP,
    // so ours joins that list instead of starting a second one.
    let list = xmp
        .find("</rdf:Bag></pdfaExtension:schemas>")
        .ok_or_else(|| fail("no schemas"))?;
    let end = xmp.rfind("</rdf:RDF>").ok_or_else(|| fail("no RDF"))?;
    let full = [
        &xmp[..list],
        &schema(),
        &xmp[list..end],
        &properties(level),
        &xmp[end..],
    ]
    .concat();
    // PDF/A readers must find the packet without decoding a filter.
    stream.dict.remove(b"Filter");
    stream.dict.remove(b"DecodeParms");
    stream.set_plain_content(full.into_bytes());
    let mut out = vec![];
    doc.save_to(&mut out).map_err(|e| fail(&e.to_string()))?;
    Ok(out)
}
