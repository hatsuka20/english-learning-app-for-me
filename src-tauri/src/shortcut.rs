//! The global shortcut that opens the add form with the copied text.

use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

use crate::windows;

/// Longer copies are not a word or a sentence, so only their start is taken.
const MAX_CHARS: usize = 500;

pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _, event: ShortcutEvent| {
            if event.state == ShortcutState::Pressed {
                open_add_form(app);
            }
        })
        .build()
}

/// Replaces the registered shortcut. Empty turns it off.
pub fn apply(app: &AppHandle, keys: &str) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    let new = (!keys.trim().is_empty())
        .then(|| keys.parse::<Shortcut>())
        .transpose()
        .map_err(|error| format!("cannot read the shortcut {keys:?}: {error}"))?;
    shortcuts
        .unregister_all()
        .map_err(|error| error.to_string())?;
    if let Some(new) = new {
        shortcuts
            .register(new)
            .map_err(|error| format!("cannot register the shortcut {keys:?}: {error}"))?;
    }
    Ok(())
}

fn open_add_form(app: &AppHandle) {
    // An image or an empty clipboard still opens the form, just without text.
    let text = app.clipboard().read_text().unwrap_or_default();
    let text: String = text.trim().chars().take(MAX_CHARS).collect();
    windows::show_add(app, &text);
}
