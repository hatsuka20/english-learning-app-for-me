// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;

#[allow(clippy::expect_used)] // Startup failure is unrecoverable.
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            tray::init(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run the eitan app");
}
