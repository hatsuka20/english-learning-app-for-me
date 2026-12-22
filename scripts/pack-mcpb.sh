#!/usr/bin/env bash
# Pack the MCP server into a Claude desktop extension (.mcpb).
# Usage: scripts/pack-mcpb.sh <path to eitan-mcp.exe> <output .mcpb>
# Needs Node. CI runs it directly; locally, run it through scripts/dev.sh.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

server=${1:?usage: scripts/pack-mcpb.sh <eitan-mcp.exe> <output.mcpb>}
output=${2:?usage: scripts/pack-mcpb.sh <eitan-mcp.exe> <output.mcpb>}

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/server"
cp crates/eitan-mcp/mcpb/manifest.json "$dir/"
cp src-tauri/icons/128x128.png "$dir/icon.png"
cp "$server" "$dir/server/eitan-mcp.exe"

# Pinned, like the other tools, so that a new release cannot change the package unnoticed.
npx -y @anthropic-ai/mcpb@2.1.2 validate "$dir/manifest.json"
npx -y @anthropic-ai/mcpb@2.1.2 pack "$dir" "$output"
