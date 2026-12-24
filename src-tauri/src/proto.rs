// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! `bw://localhost/view/<token>/<page>?s=200` draws a PDF page,
//! `bw://localhost/file/<sha>` serves a stored picture. Nothing else is reachable.

use crate::core::pdf::page_png;
use crate::state::AppState;
use std::borrow::Cow;
use tauri::http::{Response, StatusCode, header};

fn answer(
    status: StatusCode,
    mime: &str,
    body: Vec<u8>,
    keep: bool,
) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header("X-Content-Type-Options", "nosniff")
        .header(
            header::CACHE_CONTROL,
            if keep {
                "private, max-age=86400, immutable"
            } else {
                "no-store"
            },
        )
        .body(Cow::Owned(body))
        .unwrap_or_default()
}

pub fn serve(s: &AppState, path: &str, query: &str) -> Response<Cow<'static, [u8]>> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let found = match parts[..] {
        ["view", token, page] => page.parse().ok().and_then(|page: usize| {
            let scale = query
                .strip_prefix("s=")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(150.0);
            let pdf = s.shown(token)?;
            let png = page_png(pdf, page, (scale / 100.0).clamp(0.2, 4.0));
            png.map_err(|e| tracing::warn!("page: {e}"))
                .ok()
                .map(|b| ("image/png".to_string(), b))
        }),
        ["file", sha] => {
            let f = s.store().get_file(sha).ok();
            f.filter(|f| matches!(f.1.as_str(), "image/png" | "image/jpeg"))
                .map(|f| (f.1, f.2))
        }
        _ => None,
    };
    match found {
        Some((mime, body)) => answer(StatusCode::OK, &mime, body, true),
        None => answer(
            StatusCode::NOT_FOUND,
            "text/plain",
            b"Not found".to_vec(),
            false,
        ),
    }
}
