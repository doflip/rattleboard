#!/usr/bin/env bash
# Fetch the reference sources into vendor/ (gitignored) and the toolchain via mise.
# --rattle-only fetches only Rattle's sources, as CI does.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/rattle.lock
mkdir -p vendor
if [ ! -d vendor/rattle ]; then
  # The commit that the released compiler was bootstrapped from: the two must match.
  git init -q vendor/rattle
  git -C vendor/rattle remote add origin "$RATTLE_REPO"
  git -C vendor/rattle fetch -q --depth 1 origin "$RATTLE_COMMIT"
  git -C vendor/rattle checkout -q FETCH_HEAD
elif [ "$(git -C vendor/rattle rev-parse HEAD)" != "$RATTLE_COMMIT" ]; then
  echo "warning: vendor/rattle is not at $RATTLE_COMMIT (scripts/rattle.lock)" >&2
fi
[ "${1:-}" = --rattle-only ] && exit 0
. scripts/openboard.lock
if [ ! -d vendor/openboard ]; then
  git init -q vendor/openboard
  git -C vendor/openboard remote add origin "$OPENBOARD_REPO"
  git -C vendor/openboard fetch -q --depth 1 origin "$OPENBOARD_COMMIT"
  git -C vendor/openboard checkout -q FETCH_HEAD
elif [ "$(git -C vendor/openboard rev-parse HEAD)" != "$OPENBOARD_COMMIT" ]; then
  echo "warning: vendor/openboard is not at $OPENBOARD_COMMIT (scripts/openboard.lock)" >&2
fi
mise install
rustup target add x86_64-unknown-linux-musl --toolchain "$(sed -n 's/^channel = "\(.*\)"/\1/p' vendor/rattle/antt/rust-toolchain.toml)"
echo "Ready. Run scripts/fetch-compiler.sh to download the compiler, or scripts/bootstrap.sh to build it (4-6 h, ~32 GiB RAM)."
