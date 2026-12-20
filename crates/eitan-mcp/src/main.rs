//! MCP server over stdio, started by the Claude desktop app. Each tool only calls `eitan_core`.
//!
//! Only MCP messages may be written to stdout. Log to stderr, which Claude keeps in
//! `mcp-server-eitan.log`.

mod tools;

use std::{io::IsTerminal, path::PathBuf};

use anyhow::Context;
use rmcp::{ServiceExt, transport::stdio};

const DIRECT_LAUNCH_HINT: &str = "\
eitan-mcp は Claude デスクトップアプリが起動するプログラムです。直接起動しても Claude には現れません。
Claude に登録するには、eitan を起動して「設定」タブの「Claude 連携」の手順に従ってください。

Enter キーで閉じます。";

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    // Claude talks to the server through pipes. A terminal means that someone started it by hand,
    // for example by double-clicking it, and would otherwise see a window that does nothing.
    if std::io::stdin().is_terminal() {
        eprintln!("{DIRECT_LAUNCH_HINT}");
        let _ = std::io::stdin().read_line(&mut String::new());
        return Ok(());
    }
    let db_path = eitan_core::db::default_db_path(db_argument())?;
    eprintln!("eitan-mcp: using {}", db_path.display());
    let service = tools::Eitan::new(db_path)
        .serve(stdio())
        .await
        .context("cannot start the MCP session")?;
    service.waiting().await?;
    Ok(())
}

/// The value of `--db <path>`, the same option the app takes.
fn db_argument() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--db" {
            return args.next().map(PathBuf::from);
        }
    }
    None
}
