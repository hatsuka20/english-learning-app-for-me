//! Connecting the MCP server to the Claude desktop app.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::Result;

const CONFIG_FILE: &str = "claude_desktop_config.json";
const MSIX_PACKAGE: &str = "Claude_pzs8sxrjxfjjc";

/// The `claude_desktop_config.json` entry that starts the MCP server.
pub fn config_snippet(command: &Path, args: &[String]) -> String {
    let config = serde_json::json!({
        "mcpServers": {
            "eitan": {
                "command": command.to_string_lossy(),
                "args": args,
            }
        }
    });
    // Serializing a `Value` cannot fail.
    serde_json::to_string_pretty(&config).unwrap_or_default()
}

/// Where the Claude desktop app may read its configuration: the documented place under
/// `%APPDATA%`, where older MSIX packages redirect it, and where newer ones keep their data.
pub fn config_candidates(appdata: Option<&Path>, local_appdata: Option<&Path>) -> Vec<PathBuf> {
    let documented = appdata.map(|dir| dir.join("Claude").join(CONFIG_FILE));
    let msix = local_appdata.into_iter().flat_map(|dir| {
        [
            dir.join("Packages")
                .join(MSIX_PACKAGE)
                .join("LocalCache")
                .join("Roaming")
                .join("Claude")
                .join(CONFIG_FILE),
            // Seen with Claude 19.39161 from the Microsoft Store.
            dir.join("Claude-Data")
                .join(MSIX_PACKAGE.to_lowercase())
                .join(CONFIG_FILE),
        ]
    });
    documented.into_iter().chain(msix).collect()
}

/// Where the installed app puts the MCP server for Claude: outside AppData, like the database,
/// so that the MSIX version of Claude sees the same file.
pub fn default_server_path(home: &Path) -> PathBuf {
    home.join(".eitan").join("bin").join("eitan-mcp.exe")
}

/// Copies the MCP server to where the Claude configuration points, unless the same file is
/// already there. Returns whether it copied. Fails while Claude runs the old copy; the next call
/// tries again.
pub fn install_server(source: &Path, target: &Path) -> Result<bool> {
    let new = fs::read(source)?;
    if fs::read(target).is_ok_and(|installed| installed == new) {
        return Ok(false);
    }
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(target, new)?;
    Ok(true)
}
