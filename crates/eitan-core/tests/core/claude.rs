use std::{fs, path::Path};

use eitan_core::claude;

#[test]
fn snippet_is_the_desktop_config_with_the_given_command() {
    let snippet = claude::config_snippet(
        Path::new(r"C:\Users\me\.eitan\bin\eitan-mcp.exe"),
        &["--db".into(), r"C:\dev\test.db".into()],
    );
    let parsed: serde_json::Value = serde_json::from_str(&snippet).unwrap();
    assert_eq!(
        parsed,
        serde_json::json!({
            "mcpServers": {
                "eitan": {
                    "command": r"C:\Users\me\.eitan\bin\eitan-mcp.exe",
                    "args": ["--db", r"C:\dev\test.db"],
                }
            }
        })
    );
    assert!(snippet.contains('\n'), "pretty-printed for pasting");
}

#[test]
fn config_candidates_cover_the_documented_and_the_msix_locations() {
    let appdata = Path::new("/u/AppData/Roaming");
    let local = Path::new("/u/AppData/Local");
    assert_eq!(
        claude::config_candidates(Some(appdata), Some(local)),
        [
            appdata.join("Claude").join("claude_desktop_config.json"),
            local
                .join("Packages")
                .join("Claude_pzs8sxrjxfjjc")
                .join("LocalCache")
                .join("Roaming")
                .join("Claude")
                .join("claude_desktop_config.json"),
            local
                .join("Claude-Data")
                .join("claude_pzs8sxrjxfjjc")
                .join("claude_desktop_config.json"),
        ]
    );
    assert_eq!(claude::config_candidates(None, Some(local)).len(), 2);
    assert!(claude::config_candidates(None, None).is_empty());
}

#[test]
fn server_goes_next_to_the_default_database() {
    let home = Path::new("/home/me");
    assert_eq!(
        claude::default_server_path(home),
        home.join(".eitan").join("bin").join("eitan-mcp.exe")
    );
}

#[test]
fn server_is_copied_only_when_missing_or_different() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("eitan-mcp.exe");
    let target = dir.path().join("home").join("bin").join("eitan-mcp.exe");
    fs::write(&source, "v1").unwrap();

    assert!(claude::install_server(&source, &target).unwrap());
    assert_eq!(fs::read_to_string(&target).unwrap(), "v1");
    assert!(!claude::install_server(&source, &target).unwrap());

    fs::write(&source, "v2").unwrap();
    assert!(claude::install_server(&source, &target).unwrap());
    assert_eq!(fs::read_to_string(&target).unwrap(), "v2");
}

#[test]
fn missing_server_is_an_error_and_leaves_the_installed_copy() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("eitan-mcp.exe");
    fs::write(&target, "v1").unwrap();
    assert!(claude::install_server(&dir.path().join("missing.exe"), &target).is_err());
    assert_eq!(fs::read_to_string(&target).unwrap(), "v1");
}
