#!/usr/bin/env bash
# Cross-build the Windows app, its NSIS installer and the MCP server inside the dev container.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

target=x86_64-pc-windows-msvc

scripts/dev.sh bash -euo pipefail -c "
  [[ -d node_modules ]] || npm ci
  npm run tauri build -- --runner cargo-xwin --target $target
  cargo xwin build --release --locked --target $target -p eitan-mcp
"

ls -lh target/$target/release/{eitan,eitan-mcp}.exe target/$target/release/bundle/nsis/*.exe
