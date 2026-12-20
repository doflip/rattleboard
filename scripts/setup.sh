#!/usr/bin/env bash
# Fetch the reference sources into vendor/ (gitignored) and the toolchain via mise.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p vendor
[ -d vendor/rattle ]    || git clone --depth 1 https://github.com/anthropics/rattle vendor/rattle
[ -d vendor/openboard ] || git clone --depth 1 https://github.com/igorsyrbu/openboard vendor/openboard
mise install
rustup target add x86_64-unknown-linux-musl --toolchain "$(sed -n 's/^channel = "\(.*\)"/\1/p' vendor/rattle/antt/rust-toolchain.toml)"
echo "Ready. Run scripts/bootstrap.sh to build the compiler (4-6 h, ~32 GiB RAM)."
