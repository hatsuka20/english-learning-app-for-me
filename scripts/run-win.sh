#!/usr/bin/env bash
# Copy the cross-built executables to Windows and start the app against a development database.
# With --debug, use the executables from `scripts/build-win.sh --debug`.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

profile=release
[[ ${1:-} == --debug ]] && profile=debug
build=target/x86_64-pc-windows-msvc/$profile
if [[ ! -f $build/eitan.exe || ! -f $build/eitan-mcp.exe ]]; then
  echo "Executables not found. Run scripts/build-win.sh${1:+ $1} first." >&2
  exit 1
fi

# cmd.exe warns about UNC working directories, so start it from a Windows drive.
win_home=$(cd /mnt/c && cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')
win_dir="$win_home\\eitan-dev"
dest=$(wslpath -u "$win_dir")
mkdir -p "$dest"

# A running development copy locks the file. Leave an installed eitan alone.
powershell.exe -NoProfile -Command \
  "Get-Process | Where-Object Path -eq '$win_dir\\eitan.exe' | Stop-Process -PassThru | Wait-Process"

cp "$build/eitan.exe" "$build/eitan-mcp.exe" "$dest/"

powershell.exe -NoProfile -Command \
  "Start-Process -FilePath '$win_dir\\eitan.exe' -WorkingDirectory '$win_dir' -ArgumentList '--db', '\"$win_dir\\eitan-dev.db\"'"
echo "Started $win_dir\\eitan.exe"
