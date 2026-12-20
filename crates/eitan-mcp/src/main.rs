//! MCP server over stdio, started by the Claude desktop app. Each tool only calls `eitan_core`.
//!
//! Only MCP messages may be written to stdout. Log to stderr, which Claude keeps in
//! `mcp-server-eitan.log`.

mod tools;

use std::path::PathBuf;

use anyhow::Context;
use rmcp::{ServiceExt, transport::stdio};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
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
