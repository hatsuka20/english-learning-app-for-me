#!/usr/bin/env bash
# Set the version of eitan everywhere it is written: Cargo.toml (which the app and the installer
# use), package.json and the desktop extension manifest. Usage: scripts/set-version.sh 1.0.0
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

version=${1:?usage: scripts/set-version.sh <major.minor.patch>}
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Not a version: $version" >&2
  exit 1
fi

sed -i "0,/^version = \".*\"/s//version = \"$version\"/" Cargo.toml
scripts/dev.sh bash -c "
  npm version --no-git-tag-version --allow-same-version $version >/dev/null &&
  node -e '
    const fs = require(\"fs\");
    const path = \"crates/eitan-mcp/mcpb/manifest.json\";
    const manifest = JSON.parse(fs.readFileSync(path, \"utf8\"));
    manifest.version = process.argv[1];
    fs.writeFileSync(path, JSON.stringify(manifest, null, 2) + \"\n\");
  ' $version &&
  cargo update --workspace --quiet"
echo "Version set to $version. Commit the changes, then tag v$version."
