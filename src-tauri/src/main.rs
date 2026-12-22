// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod claude;
mod commands;
mod fullscreen;
mod scheduler;
mod shortcut;
mod state;
mod tray;
mod windows;

use std::path::PathBuf;

use eitan_core::{db, settings};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

use crate::state::AppState;

#[allow(clippy::expect_used)] // Startup failure is unrecoverable.
fn main() {
    let db_argument = db_argument();
    let mut builder = tauri::Builder::default();
    // `--db` marks a development run. It must be able to run next to an installed eitan.
    if db_argument.is_none() {
        // The single-instance plugin has to come first.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            windows::show_main(app);
        }));
        if !cfg!(debug_assertions) {
            builder = builder.plugin(
                tauri_plugin_autostart::Builder::new()
                    .arg(autostart::ARG)
                    .build(),
            );
        }
    }
    builder
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(shortcut::plugin())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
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
            commands::get_autostart,
            commands::set_autostart,
            commands::get_claude_setup,
            commands::reveal_claude_config,
            commands::export_data,
            commands::import_data,
        ])
        .setup(|app| {
            start(app.handle(), db_argument)
                .inspect_err(|error| log::error!("cannot start: {error}"))
        })
        .on_window_event(|window, event| {
            if window.label() == windows::QUIZ && matches!(event, WindowEvent::Destroyed) {
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    scheduler::quiz_closed(&app);
                    tray::refresh(&app);
                });
            }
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

fn start(app: &AppHandle, db_argument: Option<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    let development = db_argument.is_some();
    let db_path = db::default_db_path(db_argument)?;
    app.manage(AppState::open(&db_path)?);
    app.state::<AppState>().backup();
    claude::init(app, &db_path, development)?;
    tray::init(app)?;
    if let Err(error) = autostart::configure_on_start(app) {
        log::error!("cannot configure autostart: {error}");
    }
    let keys = app
        .state::<AppState>()
        .with_db(|conn, _| settings::load(conn))?
        .shortcut;
    // Another app may hold the keys. The settings tab says so when the user saves them again.
    if let Err(error) = shortcut::apply(app, &keys) {
        log::error!("{error}");
    }
    scheduler::start(app.clone());
    // Started by hand, the app shows that it is running. Started with Windows, it stays in the
    // tray. Development builds always open the window.
    if cfg!(debug_assertions) || !autostart::started_by_autostart() {
        windows::show_main(app);
    }
    Ok(())
}

/// The value of `--db <path>`.
fn db_argument() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip_while(|arg| arg != "--db");
    args.nth(1).map(PathBuf::from)
}
