# Porting plan

Reference: `vendor/openboard/core` (~18k lines of Rust). Target: `core/` (`board` crate) and
`cli/` (`rattleboard` binary) in Rattle.

## Constraints that shape the port

- **No SQLite.** Rattle has no C library ecosystem, so `rusqlite` is out. `db.rs` is replaced by one
  append-only log file (one JSON line per transaction), under `~/.local/share/Rattleboard/`. When the
  log outgrows its data it is swapped for a file that starts with a snapshot. See `core/src/file.rt`.
- **No serde/uuid/thiserror.** Write a small JSON reader/writer in `core/`; ids from `/dev/urandom`.
- **No GUI in Rattle.** `ffi.rs` (uniffi bindings) and the Swift/C#/Linux apps are dropped. Rattle can call C and Rust,
  which `git/` uses to start `git`; a program that does so needs libc and is linked by Rust's toolchain.
- **Interop:** `export`/`import` must speak OpenBoard's JSON export: write format 14, read 1-14, so data moves
  both ways with the real app.

## Modules, in build order

| OpenBoard | Rattleboard | Notes |
|---|---|---|
| `model.rs`, `error.rs`, `clock.rs` | `core/src/{json,model,error,clock}.rt` | **Done.** Projects, work items (`WEB-12`), types, priorities, labels, modules |
| `db.rs`, `store.rs` | `core/src/{state,file,edit,store}.rt` | **Done.** Tables in memory, the log file and its lock, the edits, and the store over them. Not ported: moves between swimlanes, the settings sheet, saving from a stale editor (`update_task_from`) (all GUI), connectors' state |
| `transfer.rs` | `core/src/{transfer,load}.rt` | Export and import **done** |
| `restore.rs` | `core/src/restore.rt` | **Done.** `entity_change` became the table of deletions in `core/src/state.rt`: without sync, only deletions ever get into it. A store from before that table opens as it is; what was deleted from it earlier has no copy |
| `search.rs` | `core/src/search.rt` | **Done.** Words in any order over titles, ids, notes, labels, modules |
| `cli.rs`, `bin/` | `cli/src/{main,command}.rt`, `core/src/tools.rt` | **Done**, with the tools it shares with the MCP server. Differences are listed below. Not ported: `import-file`, `changes`, `apply`, `discard-changes`, and the connector commands |
| `agent.rs` | `cli/src/{mcp.rt,tools.json}`, `core/src/tools.rt` | **Done.** Stdio JSON-RPC MCP server with OpenBoard's tools and schemas |
| `git.rs` | `core/src/git.rt`, `git/git_runner.rs` | **Done.** The Rust file only runs `git`; the rules are in Rattle. A project's repository is a table of its own, so a build from before it can't open a board once a repository was linked |
| `apply.rs`, `discard.rs`, `feed.rs` | later | |
| `connector/`, `external_import.rs` | dropped for now | |

## Where the command differs from `openboard`

- Each call is one transaction. OpenBoard's `edit` can save the title and then refuse the agent session.
- `project-add` and `import` make the store if there is none, since there is no app to do it. So does `mcp`, unless it
  was given a path (`--store` or `RATTLEBOARD_STORE`).
- `--store` without a path is refused instead of ignored.
- `search_tasks` works inside a batch. OpenBoard fails there ("cannot start a transaction").
- Errors about an import or export file name the file.
- `commit <ID>` shows a task's commit. OpenBoard only has that in its apps.
- Commits made in UTC can be linked. OpenBoard refuses them, since Git writes their time with a `Z`; it is kept as
  `+00:00` here, which OpenBoard can import.
- Without a linked repository, the error doesn't point to Project Settings.

## The app

`apps/gtk` is OpenBoard's app for Linux, copied from `vendor/openboard/linux` at `b682b3f`. It draws and does the same;
only its core differs. `apps/openboard-core` has the functions of OpenBoard's core that the app calls, and passes each on
to `rattleboard serve`. Differences from the original:

- Names, the app id, and the folders for settings, cache and data, so both apps can be installed side by side.
- An agent's change no longer erases a title you are typing, in the panel or in a lane's "New task" field.
  A title field that is open but unedited takes in an agent's rename.
- The default logo's bars are turned a quarter anticlockwise, and the app replaces an outdated launcher icon when it starts.
- A board that can't be opened gets a window with the reason and Retry, taken from OpenBoard's later `7edd3c4`.
- Settings can check for a newer release and install it (`apps/gtk/src/update.rs`), only when asked. OpenBoard has none.
- An info button by the app's name credits OpenBoard and opens it on GitHub.
- Saving a field of a task keeps what an agent changed in its other fields meanwhile.
- Git commits, which OpenBoard shows only on the Mac (`apps/gtk/src/commits.rs`). Project settings has the repository's
  folder, and a task's panel has its commit: choose one of the newest 50 or enter any ID, read it, copy its ID, open it
  on GitHub, or unlink it. Ctrl Alt O opens the selected task's commit and Ctrl Alt C copies its ID. The Mac's settings
  "Open commits in" and "Show commit date" are left out, and so is the commit field in the New work item form.
- Links between work items, also from the Mac only (`apps/gtk/src/links.rs`). A task's panel lists what it blocks, is
  blocked by and relates to, and its evidence; Ctrl L or the + adds one, to an open item of any project or a URL or
  path. Cards of items an unfinished item blocks have a red Blocked mark. Red chips stay red on glass cards, which
  they don't in OpenBoard's Linux app.
- Restoring a History entry, as on the Mac: the arrow on an entry sets the value it set again, as a new change
  (`restore_change`). Entries for links, the agent and creation have none.

## The GPUI experiment

`apps/desktop` is a first app with a design of its own. It is paused: OpenBoard's GTK app now runs on this core
instead. It has the projects, the board with drag and drop, the open task, search, and
new projects and tasks, and shows what agents change as it happens. Text that someone types is saved when they pause
or leave. If the board got another text meanwhile, the app asks which one to keep. An agent's change in the quarter of
a second before a save can still be overwritten; the task's history has it.

It lacks Git, claims, history and undo, the archive's list, editing labels, modules and links, import and export.

## The desktop app's server

`rattleboard serve` (`cli/src/serve.rt`, `core/src/app.rt`) isn't in OpenBoard, whose apps link its core. It takes one
JSON call per line and answers with the call's `id`. It has every tool, and what only an app needs: `get_board` (all
rows with their ids), `recent_commits`, `move_task`, `move_project`, `archive_project`, and deleting projects, lanes,
labels and modules. After any change, also the app's own, it sends `{"event":"changed","others":true}`, where `others`
says whether someone else made one; it looks for them every 250 ms. History leaves out who made an edit in the app.

Calls named `store.*` (`core/src/rows.rt`) are OpenBoard's `ProjectStore` functions, with the same arguments and rows.
`apps/compare` checks them against the original.

## What is proved

A proved crate can't depend on an unproved one, so the rules worth proving go in small crates of their own that
`core/` calls. `core/` and `cli/` stay `proved = False`.

1. **Claims: done**, in `claims/`. The code answers as `specs/Rules.antt` says. Over any number of requests, a held
   task doesn't change for sessions that don't have its key (`holder_stays`), and the first to claim a free task keeps
   it (`first_keeps`), both in `proofs/Holding.antt`. They leave out what is allowed on purpose: `force`, finishing or
   archiving the task, and changes from the command line that show no key. Not proved: that `core/src/edit.rt` does
   what the model in `specs/Task.antt` does, that the file lock lets one process write at a time, and claims without a
   key, from old export files.
2. **Task numbers: done**, in `numbers/`. Over any number of new tasks, deletions and imports, a new task gets a number
   that no task of the project ever had (`never_reused`), and each new number is above the ones given before
   (`always_rising`), both in `proofs/Fresh.antt`. When a project runs out of numbers, adding a task is refused. Left
   out: an import that replaces everything starts the counters again from the file, as in OpenBoard, and a file may
   itself give two tasks the same number. Not proved: that `core/` keeps the counter as `specs/Project.antt` does, and
   the file lock.
3. **JSON: done**, in `json/`. The writer's text is `specs/Written.antt`, byte for byte, on one line or indented. Any
   value that is written reads back as the same value (`written_then_read` in `src/back.rt`), if arrays and objects nest
   at most 127 deep and each `Number` is a JSON number that isn't an `i64`. Whatever the reader accepts is such a value,
   so it can always be written and read again (`read_written_read`). Not proved: that reading ends, what the reader does
   with JSON that the writer wouldn't write, the error messages, and the step between JSON values and the board's types
   (`json_record!` in `core/src/json.rt`). Tests and comparisons with OpenBoard cover those.
4. **Log replay: done**, in `journal/`. After any number of writes, crashes and snapshots, the log holds the board that
   its finished writes made (`log-holds` in `proofs/History.antt`, by the rules in `specs/File.antt`), and `read` gives
   exactly the finished transactions of such a file. In `proofs/Boards.antt`: keeping only the last change to each row
   makes the same board (`last-replays`), undoing a transaction's changes, the last one first, gives the board from
   before it (`undone`), and replaying a snapshot of a table gives its rows (`snapshot-replays`). `core/` changes every
   table but `meta`, which is a single row, through `journal::change`. Taken as given: a write that a crash cuts short
   leaves the start of its line and nothing else, and replacing the file is one step. Not proved: that `core/` calls
   these as the rules assume (the order in `Tx`, and `State::snapshot` over all the tables), the step between a
   transaction's JSON and its changes, the file calls and the lock, and that reading ends.

## Left out on purpose: sync and connectors

Not planned for now. The desktop app and the agents share one board file, so nothing here needs them. They are worth
porting when the board has to live on a second device, work offline on a phone, or link to an outside service.

| OpenBoard | What it does | What it needs here |
|---|---|---|
| `changes` (`feed.rs`) | Lists every edit to synced data in order, one line per change, with `--since`, `--follow`, `--skip-device` and `--connector` | A numbered feed with a device id and an edit clock on each change. The clock is in `core/src/clock.rt`, but only deletions are stamped with it so far. The log has transactions, not this feed, and a snapshot drops old ones |
| `apply` (`apply.rs`) | Takes in another device's lines. The newest clock wins per field; older and refused changes stay in history | `changes` first, and history entries with an outcome |
| `discard-changes` (`discard.rs`) | Takes back this device's edits that were never sent | `changes` and `apply` |
| `connector ...`, `connector-state` (`connector/`) | Installs, sets up, schedules and runs add-on programs, with permissions and secrets | Starting programs, and a store for secrets. The contract is `vendor/openboard/CONNECTORS.md` |
| `import-file` (`external_import.rs`) | Imports Jira CSV, Linear CSV and GitHub issues JSON, without the network | Nothing from the rows above |

Port them in that order. Claims, repository paths and history never go into the feed.
