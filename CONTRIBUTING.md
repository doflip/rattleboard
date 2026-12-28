# Contributing

Rattleboard is beta software. Contributions are welcome in small, testable slices.

## Build from source

You need x86-64 Linux with AVX2, GCC, [mise](https://mise.jdx.dev), about 10 GB of disk space, and GTK 4.12 or newer for the app.

```sh
scripts/setup.sh             # sources of Rattle and OpenBoard, into vendor/
scripts/fetch-compiler.sh    # the Rattle compiler
mise exec -- bazel build //cli:rattleboard
./bazel-bin/cli/rattleboard help
```

To install the app from the sources, put the `rattleboard` command in `~/.local/bin` first, then run `apps/gtk/install.sh`.

## Tests

```sh
mise exec -- bazel test //json:json_test //journal:journal_test //core:board_test //cli:rattleboard_test
cargo test --manifest-path apps/Cargo.toml --workspace
```

## Working rules

- Read `AGENTS.md` before changing code.
- Read the Rattle and AnTT skills before changing `.rt`, `specs/`, or `proofs/` files.
- Run the narrowest test first, then the full relevant suite.
- Keep OpenBoard export compatibility: format 14 writes, formats 1–14 read.
- Prefer focused commits in imperative mood.
- Never commit secrets, credentials, logs, caches, or vendor data.

## Proofs

The proved crates are `claims`, `numbers`, `json`, and `journal`. Changes to their specs or proofs require:

```sh
mise exec -- bazel build //claims //numbers //json //journal
```

## Pull requests

Explain the public behavior, include tests, note proof coverage, and list any remaining limitations. For sync or reconcile work, include idempotency and conflict behavior in the PR description.
