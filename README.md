# Rattleboard

A port of [OpenBoard](https://github.com/igorsyrbu/openboard)'s core, CLI and MCP server to
[Rattle](https://github.com/anthropics/rattle), a verified Rust-like language. Linux x86-64 only.

## Setup

Needs x86-64 Linux with AVX2, gcc, [mise](https://mise.jdx.dev), ~10 GB disk, and 32 GiB RAM for
the one-time compiler bootstrap.

```sh
scripts/setup.sh       # clones vendor/, installs rust + bazelisk, adds the musl target
scripts/bootstrap.sh   # builds the Rattle compiler: 4-6 hours, logs to build/bootstrap.log
bazel build //cli:rattleboard
```

See [AGENTS.md](AGENTS.md) for layout and conventions, [docs/PORTING.md](docs/PORTING.md) for the plan.

## Log

- **2026-12-20** Started the port: layout, setup scripts, the Rattle compiler bootstrapped.
- **2026-12-21** Core in Rattle: data model, export format, on-disk store with its log, edits, import and export,
  search, History restore, the `rattleboard` command and its MCP server. Proved: claims, task numbers, JSON reading and
  writing, and replaying the log. Projects link to Git repositories and tasks to commits.
- **2026-12-21** `rattleboard serve` for desktop apps; a GPUI app, started and paused.
- **2026-12-21** The app: OpenBoard's GTK 4 app for Linux, copied and renamed, running on the Rattle core through
  `apps/openboard-core`, with results checked against OpenBoard's core on random edits. Added screens the Linux app
  lacks, after OpenBoard's Mac app: Git commits, links between tasks with Blocked marks, and History restore.
- **2026-12-21** Decided: the app stays independent of any Linux distribution, so no Omarchy theme colours.
  Sync, connectors, `import-file`, swimlanes and mobile stay out for now (see [docs/PORTING.md](docs/PORTING.md)).
