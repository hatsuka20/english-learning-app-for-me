// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod state;
mod tray;
mod windows;

use std::path::PathBuf;

use eitan_core::db;
use tauri::{Manager, RunEvent};

use crate::state::AppState;

#[allow(clippy::expect_used)] // Startup failure is unrecoverable.
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::add_card,
            commands::update_card,
            commands::delete_card,
            commands::get_card,
            commands::list_cards,
            commands::list_tags,
            commands::next_quiz,
            commands::submit_review,
            commands::due_summary,
            commands::get_settings,
            commands::set_settings,
        ])
        .setup(|app| {
            app.manage(AppState::open(&db::default_db_path(db_argument())?)?);
            tray::init(app.handle())?;
            if cfg!(debug_assertions) {
                windows::show(app.handle(), windows::Screen::Add);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start the eitan app")
        .run(|_, event| {
            // Closing the last window has no exit code; "quit" in the tray menu has one.
            if let RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}

/// The value of `--db <path>`.
fn db_argument() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip_while(|arg| arg != "--db");
    args.nth(1).map(PathBuf::from)
}
