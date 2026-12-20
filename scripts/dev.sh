#!/usr/bin/env bash
# Run a command inside the development container, e.g. `scripts/dev.sh cargo test --workspace`.
# Without arguments, opens a shell.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image=eitan-dev

# Build the image only when docker/ has changed or the image is gone. A build takes minutes, so
# show its progress, on stderr to keep stdout clean for the command's own output.
hash=$(cd "$root/docker" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-16)
built=$(docker image inspect -f '{{index .Config.Labels "eitan.docker-hash"}}' "$image" 2>/dev/null || true)
if [[ $built != "$hash" ]]; then
  echo "dev.sh: building the $image image. The first build takes several minutes." >&2
  docker build --progress=plain --label "eitan.docker-hash=$hash" -t "$image" "$root/docker" >&2
fi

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
