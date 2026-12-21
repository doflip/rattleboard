# Porting plan

Reference: `vendor/openboard/core` (~18k lines of Rust). Target: `core/` (`board` crate) and
`cli/` (`rattleboard` binary) in Rattle.

## Constraints that shape the port

- **No SQLite.** Rattle has no C library ecosystem, so `rusqlite` is out. `db.rs` is replaced by one
  append-only log file (one JSON line per transaction), under `~/.local/share/Rattleboard/`. When the
  log outgrows its data it is swapped for a file that starts with a snapshot. See `core/src/file.rt`.
- **No serde/uuid/thiserror.** Write a small JSON reader/writer in `core/`; ids from `/dev/urandom`.
- **No GUI, no FFI.** `ffi.rs` (uniffi bindings) and the Swift/C#/Linux apps are dropped.
- **Interop:** `export`/`import` must speak OpenBoard's JSON export: write format 14, read 1-14, so data moves
  both ways with the real app.

## Modules, in build order

| OpenBoard | Rattleboard | Notes |
|---|---|---|
| `model.rs`, `error.rs`, `clock.rs` | `core/src/{json,model,error,clock}.rt` | **Done.** Projects, work items (`WEB-12`), types, priorities, labels, modules |
| `db.rs`, `store.rs` | `core/src/{state,file,edit,store}.rt` | **Done.** Tables in memory, the log file and its lock, the edits, and the store over them. Not ported: moves between swimlanes, the settings sheet, saving from a stale editor (`update_task_from`) (all GUI), connectors' state |
| `transfer.rs`, `restore.rs` | `core/src/transfer.rt` | Export and import **done** (loading a file is `core/src/load.rt`). Left: restore a change, which also needs a history of deleted items (`entity_change`) |
| `search.rs` | `core/src/search.rt` | **Done.** Words in any order over titles, ids, notes, labels, modules |
| `cli.rs`, `bin/` | `cli/src/{main,command}.rt`, `core/src/tools.rt` | **Done**, with the tools the MCP server will share. Differences are listed below. Not ported: `repository`, `import-file`, `restore-change`, `history` of a project, `changes`, `apply`, `discard-changes`, and the connector commands |
| `agent.rs` | `cli/src/mcp.rt` | Stdio JSON-RPC MCP over `core/src/tools.rt`: list_projects, list_tasks, next_task, get_task, search_tasks, create_task(s), create_label, create_module, update_task, claim/release_task, archive/restore_task, link/unlink_task, get_history, restore_change, set_project_repository |
| `git.rs` | later | Needs `std::process` to call `git`. Until then a task can't be linked to a commit, and `set_project_repository` is missing |
| `apply.rs`, `discard.rs`, `feed.rs` | later | |
| `connector/`, `external_import.rs` | dropped for now | |

## Where the command differs from `openboard`

- Each call is one transaction. OpenBoard's `edit` can save the title and then refuse the agent session.
- `project-add` and `import` make the store if there is none, since there is no app to do it.
- `--store` without a path is refused instead of ignored.
- `search_tasks` works inside a batch. OpenBoard fails there ("cannot start a transaction").
- Errors about an import or export file name the file.

## What to prove first

Start everything `proved = False` (Rust dialect). Good first targets for contracts:
1. **Claims:** a work item has at most one holder; `claim` fails if another agent holds it.
2. **Ids:** item numbers within a project are unique and strictly increasing.
3. **JSON:** `parse(write(x)) == x` for the export format.
4. **Log replay:** replaying the log reproduces the snapshot.
