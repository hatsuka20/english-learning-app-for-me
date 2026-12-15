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

/// Turns autostart on when the app runs for the first time, and never again.
pub fn enable_on_first_run(app: &AppHandle) -> Result<()> {
    if app.try_state::<AutoLaunchManager>().is_none() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let mut settings = state.with_db(|conn, _| settings::load(conn))?;
    if !settings.autostart_configured {
        set_enabled(app, true)?;
        settings.autostart_configured = true;
        state.with_db(|conn, _| settings::save(conn, &settings))?;
    }
    Ok(())
}
