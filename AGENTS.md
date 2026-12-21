# Rattleboard

OpenBoard's core, `openboard`-style CLI and MCP server, rewritten in Rattle for x86-64 Linux.
The desktop apps in `apps/` are Rust; they have no rules or data of their own.

## Layout

| Path | Contents |
|---|---|
| `core/` | `board` crate: model, store, history, claims, search, agent tools |
| `claims/` | Who may take, change or end a claim. Proved: `specs/` has the rules, `proofs/` the theorems |
| `numbers/` | Which number a new task gets. Proved, laid out like `claims/` |
| `json/` | JSON values, reader and writer. Proved: what is written reads back as the same value |
| `journal/` | The log's lines and what their changes make. Proved: after writes, crashes and snapshots it holds the right board |
| `git/` | The one Rust file: it starts `git` for `core/src/git.rt`, since Rattle's library can't start programs |
| `cli/` | `rattleboard` binary; `rattleboard mcp` is the stdio MCP server, and `rattleboard serve` what the desktop app talks to |
| `apps/client/` | Rust: starts `rattleboard serve`, sends its calls and reads its rows. No graphics |
| `apps/desktop/` | A paused experiment in Rust and GPUI, with a design of its own. `desk.rs` holds its state and talks to the board, the other files draw it |
| `vendor/openboard/` | Reference implementation (Rust). Read-only. |
| `vendor/rattle/` | Compiler, std library, skills. Read-only. |
| `docs/PORTING.md` | What is ported, what is replaced, what is dropped |

`vendor/` is gitignored; `scripts/setup.sh` recreates it.

## Before writing code

- Rattle is not Rust, AnTT is not Lean. Read `.claude/skills/rattle/SKILL.md` before any `.rt`,
  `specs/` or `proofs/` work, and `.claude/skills/antt/SKILL.md` before any `.antt`.
- The compiler must exist at `vendor/rattle/rattle/build/rattle`. If it doesn't, do not start
  `scripts/bootstrap.sh` yourself: it takes 4-6 hours and ~32 GiB; ask first.

## Building

- Fast loop, no proofs: `vendor/rattle/rattle/build/rattle build --unproved` (supports `--watch`).
- Proofs: `bazel run //claims:claims.dev` while editing; only `bazel build //claims` gives a verdict. The same for `numbers`, `journal` and `json` (its build takes about 1.5 minutes).
- Tests: `bazel test //json:json_test //journal:journal_test //core:board_test //cli:rattleboard_test`.
- GPUI experiment: `cargo test` and `cargo run -p rattleboard-desktop -- --store PATH` in `apps/`. Both use the installed
  `rattleboard`, or the one in `RATTLEBOARD_BIN`. Without `--store` it opens the real board.
- Full: `bazel build //cli:rattleboard` (Bazelisk via mise). Crates start `proved = False`;
  turn proofs on per crate as contracts land.
- Data must stay compatible with OpenBoard's JSON export (writes format 14, reads 1-14) so `import`/`export` round-trip.
