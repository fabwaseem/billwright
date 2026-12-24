// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

pub mod commands;
pub mod core;
pub mod db;
pub mod desk;
pub mod error;
pub mod ocr;
mod proto;
#[cfg(windows)]
mod snap;
pub mod state;

use std::path::PathBuf;
use tauri::Manager;
use tauri_specta::{Builder, collect_commands};

fn ipc() -> Builder<tauri::Wry> {
    use commands::*;
    Builder::<tauri::Wry>::new()
        .dangerously_cast_bigints_to_number()
        .commands(collect_commands![
            app::boot,
            app::words,
            app::set_theme,
            app::set_view,
            app::open_workspace,
            app::reset_sample,
            app::save_profile,
            app::choose_logo,
            app::open_source,
            app::open_website,
            app::open_legal,
            app::open_data_folder,
            app::export_all,
            app::restore_all,
            app::logbook,
            app::verify,
            documents::ledger,
            documents::document,
            documents::evaluate,
            documents::with_client,
            documents::new_document,
            documents::save_draft,
            documents::delete_draft,
            documents::restore_draft,
            documents::issue,
            documents::send_quote,
            documents::set_quote,
            documents::duplicate,
            documents::invoice_from_quote,
            documents::deposit_from_quote,
            documents::credit_note,
            documents::add_payment,
            documents::remove_payment,
            documents::proof,
            documents::save_document,
            documents::open_pdf,
            documents::draft_mail,
            documents::open_mail,
            records::clients,
            records::save_client,
            records::items,
            records::save_item,
            records::recurring,
            records::save_recurring,
            records::plan_from,
            records::run_recurring,
            records::expenses,
            records::save_expense,
            records::choose_receipt,
            records::view_file,
            records::save_file,
            records::delete_record,
            records::restore_record,
            received::received,
            received::choose_received,
            received::drop_received,
            received::received_pdf,
            received::received_xml,
            received::received_mail,
            received::rewrite_received,
            received::open_received_mail,
            bank::sort_files,
            bank::choose_files,
            bank::stop_sorting,
            bank::bank,
            bank::book_movement,
            bank::book_sure,
            bank::unbook,
            bank::remove_statement,
            bank::restore_records,
            bank::waiting,
            bank::attach_receipt,
            bank::detach_receipt,
            bank::closing,
            bank::mark_filed,
            bank::hand_over,
            bank::vat_pdf,
            bank::show_handed,
            people::choose_people,
            people::add_people,
            people::delete_records,
            books::report,
            books::export_books,
        ])
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Tests point this at a folder of their own.
    let test_dir = std::env::var_os("BILLWRIGHT_DATA_DIR").map(PathBuf::from);
    let root = match &test_dir {
        Some(d) => d.clone(),
        None => app.path().app_local_data_dir()?,
    };
    std::fs::create_dir_all(&root)?;
    let native = || Box::new(desk::Native(app.handle().clone()));
    #[cfg(debug_assertions)]
    let desk: Box<dyn desk::Desk> = if test_dir.is_some() {
        Box::new(desk::Scripted(root.clone()))
    } else {
        native()
    };
    #[cfg(not(debug_assertions))]
    let desk: Box<dyn desk::Desk> = native();
    app.manage(state::AppState::new(root, desk)?);
    if let Some(w) = app.get_webview_window("main") {
        #[cfg(windows)]
        snap::install(&w);
        // The page shows the window once it has drawn. If it never does, show it anyway.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let _ = w.show();
            // The browser part can fail to start. Say so rather than show an empty window.
            std::thread::sleep(std::time::Duration::from_secs(26));
            if !commands::app::STARTED.load(std::sync::atomic::Ordering::Relaxed) {
                tell(&format!(
                    "Billwright could not draw its window. Your books are safe.\n\nStart it again. If this keeps happening, {}",
                    if cfg!(windows) {
                        "restart Windows or repair Microsoft Edge WebView2 in Settings > Apps."
                    } else {
                        "restart the computer and install its pending updates."
                    }
                ));
                std::process::exit(1);
            }
        });
    }
    Ok(())
}

pub fn run() {
    use tauri_plugin_window_state::StateFlags;
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    let ipc = ipc();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // Restoring "visible" would show an empty window before the page has drawn.
                .with_state_flags(
                    StateFlags::all() & !StateFlags::VISIBLE & !StateFlags::DECORATIONS,
                )
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    let ran = app
        .register_asynchronous_uri_scheme_protocol("bw", |ctx, req, out| {
            let app = ctx.app_handle().clone();
            // Drawing a page takes a moment, so it never runs on the window's thread.
            std::thread::spawn(move || {
                let u = req.uri();
                out.respond(proto::serve(&app.state::<state::AppState>(), u.path(), u.query().unwrap_or_default()));
            });
        })
        .invoke_handler(ipc.invoke_handler())
        .setup(|app| {
            if let Err(e) = setup(app) {
                tell(&format!(
                    "Billwright could not start. {e}\n\nCheck that the drive has free space and that you can write to your own data folder, then start it again."
                ));
                return Err(e);
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = ran {
        tracing::error!("stopped: {e}");
    }
}

/// A plain message box, for the one moment when there is no window yet.
fn tell(text: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        use windows::core::{HSTRING, w};
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(text),
                w!("Billwright"),
                MB_OK | MB_ICONERROR,
            )
        };
    }
    #[cfg(not(windows))]
    eprintln!("{text}");
}

#[cfg(test)]
mod tests {
    /// Keeps `src/lib/bindings.ts` in step with the commands.
    #[test]
    fn export_bindings() {
        super::ipc()
            .export(
                specta_typescript::Typescript::default()
                    .header("// Generated by `cargo test export_bindings`. Do not edit.\n"),
                "../src/lib/bindings.ts",
            )
            .unwrap();
    }
}
