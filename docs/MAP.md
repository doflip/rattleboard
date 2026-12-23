# Map

The repo has two halves: the Rattle side holds all the rules and data, and the Rust apps in `apps/`
are screens on top of it. If you only remember three folders: `apps/gtk` (what you see), `core`
(what it does) and `cli` (the door between them).

## How it connects

Each arrow means "uses".

```
 apps/gtk (the real app)       apps/desktop (paused)
        │                             │
        ▼                             │
 apps/openboard-core                  │
        │                             │
        └────────► apps/client ◄──────┘
                       │  starts `rattleboard serve`
                       ▼
 you / agents ──►     cli/        the `rattleboard` command + MCP server
                       │
                       ▼
                     core/        the board itself
                       │
     ┌─────────┬───────┼────────┬─────────┐
     ▼         ▼       ▼        ▼         ▼
  claims/  numbers/  journal/  json/     git/
                       │        ▲
                       └────────┘
```

## Folders

```
rattleboard-app/
├── core/              the board: tasks, projects, edits, search, history
├── cli/               the command, MCP server and `serve`
│
├── claims/            who may take or end a task          ┐
├── numbers/           which number a new task gets        │ small proved
├── journal/           the on-disk log, crash-safe         │ crates
├── json/              JSON reading and writing            ┘
├── git/               small Rust helper that runs `git`
│
├── apps/
│   ├── gtk/             ★ the desktop app
│   ├── openboard-core/  lets the GTK app talk to our core
│   ├── client/          starts `rattleboard serve` and talks to it
│   ├── compare/         checks our answers against OpenBoard's
│   └── desktop/         GPUI experiment, paused
│
├── docs/              this map, and PORTING.md: what is ported, replaced or dropped
├── scripts/           setup.sh, and bootstrap.sh (takes 4-6 hours!)
├── .claude/skills/    Rattle and AnTT guides for agents
│
└── ignore: vendor/ (read-only reference), bazel-*, build/,
            tools/ (Bazel wrapper), apps/target/
```

In the proved crates, `src/` is the code, `specs/` the rules, and `proofs/` the proof that the code
follows them.

## Where to go

| To change... | Go to |
|---|---|
| How the app looks | `apps/gtk/src/` |
| What an edit does | `core/src/edit.rt` |
| What a task or project contains | `core/src/model.rt` |
| Search | `core/src/search.rt` |
| What agents can do | `core/src/tools.rt` and `cli/src/tools.json` |
| Command-line options | `cli/src/command.rt` |
| Data the app receives | `core/src/rows.rt`, then `apps/openboard-core/` |
