<p align="center">
  <img src="docs/images/banner.svg" alt="Rattleboard: OpenBoard, rewritten in Rattle" width="900">
</p>

<p align="center">
  <a href="https://github.com/doflip/rattleboard/actions/workflows/proofs.yml"><img src="https://github.com/doflip/rattleboard/actions/workflows/proofs.yml/badge.svg?branch=main" alt="Proofs"></a>
  <a href="https://github.com/doflip/rattleboard/releases"><img src="https://img.shields.io/github/v/release/doflip/rattleboard?include_prereleases&filter=v*&label=beta" alt="Newest beta"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/doflip/rattleboard" alt="MIT license"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#connect-your-agent">Connect your agent</a> ·
  <a href="#what-is-proved">What is proved</a> ·
  <a href="https://github.com/doflip/rattleboard/discussions">Discussions</a>
</p>

Rattleboard is [OpenBoard](https://github.com/igorsyrbu/openboard)'s core, command line and MCP server, rewritten in
[Rattle](https://github.com/anthropics/rattle), with OpenBoard's GTK 4 app for Linux on top. You and your coding agents
share one task board, kept in a file on your computer.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/board-dark.png">
    <img src="docs/images/board-light.png" alt="A project's board in Rattleboard, with its lanes, labels and modules" width="900">
  </picture>
</p>

- **One board for people and agents.** Use the app, the `rattleboard` command or the MCP server. A change made in one shows up in the others.
- **Claims.** An agent claims a task before it starts, so two agents don't work on the same one.
- **History.** Every change to a task is kept, and most can be restored.
- **Git.** Link a project to its repository, and tasks to their commits.
- **Yours to move.** Import and export use OpenBoard's JSON format.

## An agent at work

<p align="center">
  <img src="docs/images/demo.gif" alt="An agent finds the next task, claims it and moves it to Review; the card moves on the board" width="900">
</p>

## Install

You need x86-64 Linux with AVX2, GTK 4.12 and glibc 2.39 or newer (Ubuntu 24.04, for example).

Download `rattleboard-<version>-linux-x86_64.tar.gz` from the
[releases](https://github.com/doflip/rattleboard/releases), then:

```sh
tar xf rattleboard-*-linux-x86_64.tar.gz
cd rattleboard-*-linux-x86_64
./install.sh
```

This installs the app and the command into `~/.local`. The app's Settings can check for newer releases and install them.

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md#build-from-source).

## Connect your agent

```sh
claude mcp add rattleboard -- rattleboard mcp    # Claude Code
codex mcp add rattleboard -- rattleboard mcp     # Codex
```

Any other MCP client can start `rattleboard mcp` over stdio. Agents without MCP can use the command;
`rattleboard help` explains it to them.

## What is proved

Four parts of the core have machine-checked proofs, which run on every push to `main`:

| Part | What the proofs cover |
|---|---|
| [`claims/`](claims) | Who may take, change or end a claim |
| [`numbers/`](numbers) | A task number is never used twice |
| [`json/`](json) | JSON reads back as the value that was written |
| [`journal/`](journal) | The log holds the right board after writes, crashes and snapshots |

The rest of the core, the command and the app are tested, not proved. [docs/MAP.md](docs/MAP.md) shows how the parts fit
together.

## Your data

The board is one file, `~/.local/share/Rattleboard/Rattleboard.jsonl`. Set `RATTLEBOARD_STORE` or pass `--store` to use
another.

```sh
rattleboard export backup.json    # all projects, in OpenBoard's format
rattleboard import backup.json
```

## Status

This is a public beta. Sync and connectors to other services don't exist yet.
[docs/PORTING.md](docs/PORTING.md) lists what is ported from OpenBoard and what differs.

Questions and ideas go in [Discussions](https://github.com/doflip/rattleboard/discussions), bugs in
[issues](https://github.com/doflip/rattleboard/issues), and security problems as [SECURITY.md](SECURITY.md) describes.

## License

[MIT](LICENSE). The app in `apps/gtk/` is copied from OpenBoard, under [its own MIT license](apps/gtk/LICENSE).
