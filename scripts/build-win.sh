#!/usr/bin/env bash
# Cross-build the Windows app, its NSIS installer and the MCP server inside the dev container.
# With --debug, build only the executables, with the development settings enabled.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

target=x86_64-pc-windows-msvc
profile=release
tauri_flags=
cargo_flags=--release
if [[ ${1:-} == --debug ]]; then
  profile=debug
  tauri_flags="--debug --no-bundle"
  cargo_flags=
fi

# The app bundles the MCP server (src-tauri/tauri.windows.conf.json), so build that first.
scripts/dev.sh bash -euo pipefail -c "
  npm ci --prefer-offline --no-audit --no-fund
  cargo xwin build $cargo_flags --locked --target $target -p eitan-mcp
  mkdir -p src-tauri/binaries
  cp target/$target/$profile/eitan-mcp.exe src-tauri/binaries/eitan-mcp-$target.exe
  npm run tauri build -- $tauri_flags --runner cargo-xwin --target $target
"

ls -lh target/$target/$profile/{eitan,eitan-mcp}.exe
if [[ $profile == release ]]; then
  ls -lh target/$target/release/bundle/nsis/*.exe
fi
