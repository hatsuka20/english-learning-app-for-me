//! Starting with Windows. Development runs do not load the plugin, so that a development copy
//! never registers itself.

use eitan_core::settings;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::AutoLaunchManager;

use crate::state::AppState;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// `None` in development runs.
pub fn is_enabled(app: &AppHandle) -> Result<Option<bool>> {
    Ok(app
        .try_state::<AutoLaunchManager>()
        .map(|manager| manager.is_enabled())
        .transpose()?)
}

pub fn set_enabled(app: &AppHandle, enabled: bool) -> Result<()> {
    let Some(manager) = app.try_state::<AutoLaunchManager>() else {
        return Ok(());
    };
    if enabled {
        manager.enable()?;
    } else {
        manager.disable()?;
    }
    Ok(())
}

/// Marks a start by autostart, so that it can stay in the tray.
pub const ARG: &str = "--autostart";

pub fn started_by_autostart() -> bool {
    std::env::args_os().skip(1).any(|arg| arg == ARG)
}

/// Turns autostart on when the app runs for the first time. Later, if autostart is on, points it
/// at this executable: the first run may have been another copy, such as one in Downloads before
/// installing.
pub fn configure_on_start(app: &AppHandle) -> Result<()> {
    let Some(manager) = app.try_state::<AutoLaunchManager>() else {
        return Ok(());
    };
    let state = app.state::<AppState>();
    let mut settings = state.with_db(|conn, _| settings::load(conn))?;
    if !settings.autostart_configured {
        manager.enable()?;
        settings.autostart_configured = true;
        state.with_db(|conn, _| settings::save(conn, &settings))?;
    } else if manager.is_enabled()? {
        // Rewrites the registered command with the current path and arguments.
        manager.enable()?;
    }
    Ok(())
}
