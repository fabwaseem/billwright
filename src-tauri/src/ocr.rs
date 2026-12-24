// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Text of a receipt. A PDF usually carries it; a photo or a scan is read by the text
//! recognition built into Windows. Everything stays on this PC.

use crate::core::pdf;

/// Enough of a receipt to work with: some letters and an amount.
fn useful(t: &str) -> bool {
    t.chars().filter(|c| c.is_alphanumeric()).count() > 25
        && t.as_bytes().windows(4).any(|w| {
            w[0].is_ascii_digit()
                && (w[1] == b',' || w[1] == b'.')
                && w[2].is_ascii_digit()
                && w[3].is_ascii_digit()
        })
}

/// `None` when nothing could be read. The receipt is still kept then.
pub fn text_of(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.to_vec();
    // Decoders for files from outside: a crash in one must not take the app down.
    std::panic::catch_unwind(move || {
        if bytes.starts_with(b"%PDF") {
            let own = from_pdf(&bytes).unwrap_or_default();
            if useful(&own) {
                return Some(own);
            }
            if cfg!(not(windows)) {
                return None;
            }
            let pages = pdf::page_count(bytes.clone()).ok()?.min(2);
            let mut out = String::new();
            for i in 0..pages {
                let png = pdf::page_png(bytes.clone(), i, 2.6).ok()?;
                out.push_str(&from_picture(&png).unwrap_or_default());
                out.push('\n');
            }
            Some(out).filter(|t| !t.trim().is_empty())
        } else {
            from_picture(&bytes)
        }
    })
    .ok()?
}

fn from_pdf(bytes: &[u8]) -> Option<String> {
    let d = lopdf::Document::load_mem(bytes).ok()?;
    let pages: Vec<u32> = d.get_pages().keys().copied().take(3).collect();
    d.extract_text_with_limit(&pages, 32 << 20).ok()
}

#[cfg(windows)]
fn from_picture(bytes: &[u8]) -> Option<String> {
    use image::{ImageDecoder, ImageReader};
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(600 << 20);
    reader.limits(limits);
    let mut dec = reader.into_decoder().ok()?;
    // Phones store photos sideways and note the turn beside them.
    let turn = dec.orientation().ok();
    let mut img = image::DynamicImage::from_decoder(dec).ok()?;
    if let Some(t) = turn {
        img.apply_orientation(t);
    }
    let most = 3200;
    if img.width().max(img.height()) > most {
        img = img.resize(most, most, image::imageops::FilterType::Triangle);
    } else if img.width().max(img.height()) < 900 {
        img = img.resize(1800, 1800, image::imageops::FilterType::CatmullRom);
    }
    let grey = img.into_luma8();
    // The recogniser wants a thread that belongs to nobody else.
    std::thread::spawn(move || recognise(&grey).ok())
        .join()
        .ok()?
}

/// No reader on Linux and macOS yet. The page says so.
#[cfg(not(windows))]
fn from_picture(_: &[u8]) -> Option<String> {
    None
}

#[cfg(windows)]
fn recognise(img: &image::GrayImage) -> windows::core::Result<String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
    // SAFETY: called once on a thread made for this, before any other WinRT call on it.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
    let w = DataWriter::new()?;
    w.WriteBytes(img.as_raw())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &w.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        img.width() as i32,
        img.height() as i32,
    )?;
    let result = OcrEngine::TryCreateFromUserProfileLanguages()?
        .RecognizeAsync(&bitmap)?
        .join()?;
    // It returns blocks. A receipt is read across: "Total" left, the sum far right.
    let mut words: Vec<(f32, f32, f32, String)> = vec![];
    for l in result.Lines()? {
        for x in l.Words()? {
            let r = x.BoundingRect()?;
            words.push((
                r.Y + r.Height / 2.0,
                r.X,
                r.Height,
                x.Text()?.to_string_lossy(),
            ));
        }
    }
    Ok(rows(words))
}

/// Words that stand at the same height make a row.
#[cfg(any(windows, test))]
fn rows(mut words: Vec<(f32, f32, f32, String)>) -> String {
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rows: Vec<(f32, Vec<(f32, String)>)> = vec![];
    for (y, x, h, t) in words {
        match rows.last_mut() {
            Some(r) if (y - r.0).abs() < h.max(8.0) * 0.6 => r.1.push((x, t)),
            _ => rows.push((y, vec![(x, t)])),
        }
    }
    rows.into_iter()
        .map(|(_, mut r)| {
            r.sort_by(|a, b| a.0.total_cmp(&b.0));
            r.into_iter().map(|x| x.1).collect::<Vec<_>>().join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_read_across() {
        let w = |y, x, t: &str| (y, x, 20.0, t.to_string());
        assert_eq!(
            rows(vec![
                w(10.0, 300.0, "9,90"),
                w(12.0, 5.0, "Total"),
                w(60.0, 5.0, "Danke")
            ]),
            "Total 9,90\nDanke"
        );
    }

    #[test]
    fn rubbish_does_no_harm() {
        for b in [
            &b"%PDF-1.7\n%%EOF"[..],
            b"\x89PNG\r\n\x1a\nxx",
            b"",
            b"\xff\xd8\xff\xe0junk",
        ] {
            assert!(text_of(b).is_none());
        }
    }
}
