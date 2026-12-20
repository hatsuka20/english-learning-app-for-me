//! Puts the bundled MCP server where Claude can start it, and tells the settings screen how to
//! connect it. The rules are in `eitan_core::claude`.

use std::path::{Path, PathBuf};

use eitan_core::claude;
use serde::Serialize;
use tauri::{AppHandle, Manager};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// How Claude should start the MCP server.
pub struct ServerLaunch {
    path: PathBuf,
    args: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ClaudeSetup {
    /// To paste into `claude_desktop_config.json`.
    snippet: String,
    server_path: String,
    /// False until the server has been copied there.
    server_exists: bool,
    config_files: Vec<ConfigFile>,
}

#[derive(Debug, Serialize)]
pub struct ConfigFile {
    path: String,
    exists: bool,
}

/// An installed app copies the server to `~/.eitan/bin`. A development run (`--db`) uses the
/// server next to its executable and passes the same database, so that it never replaces the
/// installed copy.
pub fn init(app: &AppHandle, db_path: &Path, development: bool) -> Result<()> {
    let bundled = std::env::current_exe()?
        .parent()
        .ok_or("the executable has no directory")?
        .join("eitan-mcp.exe");
    let launch = if development {
        ServerLaunch {
            path: bundled,
            args: vec!["--db".into(), db_path.to_string_lossy().into_owned()],
        }
    } else {
        let home = std::env::home_dir().ok_or("the home directory is unknown")?;
        let path = claude::default_server_path(&home);
        let target = path.clone();
        // Claude may be running the old copy; then the next start tries again.
        std::thread::spawn(move || match claude::install_server(&bundled, &target) {
            Ok(true) => log::info!("installed the MCP server at {}", target.display()),
            Ok(false) => {}
            Err(error) => log::warn!("cannot install the MCP server: {error}"),
        });
        ServerLaunch { path, args: vec![] }
    };
    app.manage(launch);
    Ok(())
}

pub fn setup(app: &AppHandle) -> ClaudeSetup {
    let launch = app.state::<ServerLaunch>();
    ClaudeSetup {
        snippet: claude::config_snippet(&launch.path, &launch.args),
        server_path: launch.path.to_string_lossy().into_owned(),
        server_exists: launch.path.is_file(),
        config_files: config_candidates()
            .into_iter()
            .map(|path| ConfigFile {
                exists: path.is_file(),
                path: path.to_string_lossy().into_owned(),
            })
            .collect(),
    }
}

/// Opens Explorer at one of the configuration files the setup listed.
pub fn reveal_config(index: usize) -> Result<()> {
    let path = config_candidates()
        .into_iter()
        .nth(index)
        .filter(|path| path.is_file())
        .ok_or("the configuration file does not exist")?;
    tauri_plugin_opener::reveal_item_in_dir(path)?;
    Ok(())
}

fn config_candidates() -> Vec<PathBuf> {
    let dir = |name| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    claude::config_candidates(dir("APPDATA").as_deref(), dir("LOCALAPPDATA").as_deref())
}
