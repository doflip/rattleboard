#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

mise exec -- bazel build //cli:rattleboard
mise exec -- bazel test //json:json_test //journal:journal_test //core:board_test //cli:rattleboard_test
mise exec -- bazel build //claims //numbers //json //journal
cargo test --manifest-path apps/Cargo.toml --workspace

./bazel-bin/cli/rattleboard version
./bazel-bin/cli/rattleboard help >/dev/null

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
./bazel-bin/cli/rattleboard --store "$TMP/board.jsonl" project-add Smoke --key SMOKE >/dev/null
./bazel-bin/cli/rattleboard --store "$TMP/board.jsonl" add SMOKE "Release smoke test" >/dev/null
./bazel-bin/cli/rattleboard --store "$TMP/board.jsonl" tasks SMOKE >/dev/null
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}\n' | ./bazel-bin/cli/rattleboard mcp --store "$TMP/board.jsonl" >/dev/null

echo "release-smoke-passed"
