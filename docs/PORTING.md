# Porting plan

Reference: `vendor/openboard/core` (~18k lines of Rust). Target: `core/` (`board` crate) and
`cli/` (`rattleboard` binary) in Rattle.

## Constraints that shape the port

- **No SQLite.** Rattle has no C library ecosystem, so `rusqlite` is out. Replace `db.rs` with an
  append-only log file (one JSON line per change) plus a snapshot, under
  `~/.local/share/Rattleboard/`. History falls out of the log for free.
- **No serde/uuid/thiserror.** Write a small JSON reader/writer in `core/`; ids from `/dev/urandom`.
- **No GUI, no FFI.** `ffi.rs` (uniffi bindings) and the Swift/C#/Linux apps are dropped.
- **Interop:** `export`/`import` must speak OpenBoard's JSON export: write format 14, read 1-14, so data moves
  both ways with the real app.

## Modules, in build order

| OpenBoard | Rattleboard | Notes |
|---|---|---|
| `model.rs`, `error.rs`, `clock.rs` | `core/src/{json,model,error,clock}.rt` | **Done.** Projects, work items (`WEB-12`), types, priorities, labels, modules |
| `db.rs`, `store.rs` | `core/src/store.rt` | Log + snapshot store; file lock for concurrent agents |
| `transfer.rs`, `restore.rs` | `core/src/transfer.rt` | File reading, checks and writing **done**. Left for the store: loading it (unknown projects, themes, claims), restore a change |
| `search.rs` | `core/src/search.rt` | Words in any order over titles, ids, notes, labels, modules |
| `cli.rs`, `bin/` | `cli/src/main.rt` | Same subcommands as `openboard` (see `vendor/openboard/AGENTS.md#command`) |
| `agent.rs` | `cli/src/mcp.rt` | Stdio JSON-RPC MCP: list_projects, list_tasks, next_task, get_task, search_tasks, create_task(s), create_label, create_module, update_task, claim/release_task, archive/restore_task, link/unlink_task, get_history, restore_change, set_project_repository |
| `git.rs` | later | Needs `std::process` to call `git` |
| `apply.rs`, `discard.rs`, `feed.rs` | later | |
| `connector/`, `external_import.rs` | dropped for now | |

## What to prove first

Start everything `proved = False` (Rust dialect). Good first targets for contracts:
1. **Claims:** a work item has at most one holder; `claim` fails if another agent holds it.
2. **Ids:** item numbers within a project are unique and strictly increasing.
3. **JSON:** `parse(write(x)) == x` for the export format.
4. **Log replay:** replaying the log reproduces the snapshot.
