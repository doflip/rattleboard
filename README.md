# Rattleboard

[![Proofs](https://github.com/doflip/rattleboard/actions/workflows/proofs.yml/badge.svg?branch=main)](https://github.com/doflip/rattleboard/actions/workflows/proofs.yml)

Rattleboard is a local project board for people and AI coding agents. It combines a verified Rattle core,
a Linux GTK desktop app, a command-line interface, and an MCP server.

This is a public beta for Linux x86-64. Sync and external connectors are not yet implemented.

[![Proofs](https://github.com/doflip/rattleboard/actions/workflows/proofs.yml/badge.svg)](https://github.com/doflip/rattleboard/actions/workflows/proofs.yml)

## What it does

- Projects, lanes, tasks, labels, modules, priorities, due dates, history and undo.
- Task claims shared by agents and people.
- Git repositories and task commits.
- Links and evidence between tasks.
- OpenBoard-compatible JSON import/export.
- A stdio MCP server for coding agents.
- A GTK 4 desktop app with local, on-disk data.

## Requirements

- Linux x86-64 with AVX2.
- GCC.
- `mise`.
- About 10 GB disk for the source and toolchain setup.
- GTK 4.12 or newer for the desktop app.

## Build from source

```sh
scripts/setup.sh
scripts/fetch-compiler.sh
mise exec -- bazel build //cli:rattleboard
```

Run the CLI:

```sh
./bazel-bin/cli/rattleboard help
./bazel-bin/cli/rattleboard projects
```

Run the tests:

```sh
mise exec -- bazel test //json:json_test //journal:journal_test //core:board_test //cli:rattleboard_test
mise exec -- bazel build //claims //numbers //json //journal
cargo test --manifest-path apps/Cargo.toml --workspace
```

The [releases](https://github.com/doflip/rattleboard/releases) from `v0.0.1-beta.2` on have the app and the command together,
for x86-64 Linux with GTK 4.12 and glibc 2.39 or later (Ubuntu 24.04 or newer). Unpack
`rattleboard-<version>-linux-x86_64.tar.gz` and run its `./install.sh`, which installs both into `~/.local`.
After that, Settings has a button that checks for a newer release and installs it.

From the sources, with the `rattleboard` command already in `~/.local/bin`:

```sh
cd apps/gtk
./install.sh
```

## MCP

Add Rattleboard to Claude Code:

```sh
claude mcp add rattleboard -- rattleboard mcp
```

The board uses `~/.local/share/Rattleboard/Rattleboard.jsonl` by default. Set `RATTLEBOARD_STORE` or pass `--store` to use a separate board.

See [docs/MAP.md](docs/MAP.md) for the architecture and [docs/PORTING.md](docs/PORTING.md) for implementation and compatibility status.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) before making changes. Rattle and AnTT-specific rules apply to `.rt`, `specs/`, and `proofs/` files.

## License

MIT, see [LICENSE](LICENSE). `apps/gtk/` is copied from OpenBoard under its own MIT license.
