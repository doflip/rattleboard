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
