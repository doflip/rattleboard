#!/usr/bin/env bash
# Build the Rattle compiler into vendor/rattle/rattle/build/rattle. Logs to build/bootstrap.log.
# Pass build/rattle (relative to vendor/rattle/rattle) to rebuild from an existing compiler (~45 min).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$root/build"
cd "$root/vendor/rattle/rattle"
if [ -x build/rattle ] && [ $# -eq 0 ]; then echo "Compiler already at $PWD/build/rattle"; exit 0; fi
avail=$(awk '/MemAvailable/ {print int($2/1048576)}' /proc/meminfo)
[ "$avail" -ge 28 ] || echo "warning: only ${avail} GiB available; bootstrap wants ~32 GiB. Free memory or add swap." >&2
(cd ../antt && rustup target add x86_64-unknown-linux-musl)
./bootstrap.sh "$@" 2>&1 | tee "$root/build/bootstrap.log"
