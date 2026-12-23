#!/usr/bin/env bash
# Download the bootstrapped Rattle compiler into vendor/rattle/rattle/build/rattle and check its hash,
# in place of scripts/bootstrap.sh. Run scripts/setup.sh first.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/rattle.lock
out=vendor/rattle/rattle/build/rattle
[ -d vendor/rattle/rattle ] || { echo "vendor/rattle is missing: run scripts/setup.sh" >&2; exit 1; }
if [ -x "$out" ] && echo "$COMPILER_SHA256  $out" | sha256sum -c --quiet 2>/dev/null; then
  echo "Compiler already at $out"; exit 0
fi
mkdir -p "$(dirname "$out")"
curl -fsSL -o "$out.part" "$COMPILER_URL"
echo "$COMPILER_SHA256  $out.part" | sha256sum -c --quiet
chmod +x "$out.part"
mv "$out.part" "$out"
echo "Compiler at $out"
