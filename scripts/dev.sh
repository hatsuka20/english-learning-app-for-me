#!/usr/bin/env bash
# Run a command inside the development container, e.g. `scripts/dev.sh cargo test --workspace`.
# Without arguments, opens a shell.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image=eitan-dev

# Cached after the first run. Build output goes to stderr so that stdout stays clean.
docker build -q -t "$image" "$root/docker" >/dev/null

# Cap parallelism by memory: linking Tauri on many cores exhausts a small WSL VM.
mem_gib=$(awk '/MemTotal/ {print int($2 / 1048576)}' /proc/meminfo)
cores=$(nproc)
jobs=$((mem_gib * 2 < cores ? mem_gib * 2 : cores))

args=(--rm --init -i
  -u "$(id -u):$(id -g)"
  -v "$root:/workspace"
  -v eitan-cache:/cache
  -e "CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$((jobs > 0 ? jobs : 1))}")
[[ -t 0 && -t 1 ]] && args+=(-t)

if [[ $# -eq 0 ]]; then
  set -- bash
elif [[ "$*" == "npm run dev" ]]; then
  # Make the Vite dev server reachable from a browser on the host.
  args+=(-p 127.0.0.1:1420:1420)
  set -- npm run dev -- --host 0.0.0.0
fi

exec docker run "${args[@]}" "$image" "$@"
