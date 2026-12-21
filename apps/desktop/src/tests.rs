//! Drives the window with a mouse and a keyboard that aren't there, against the real `rattleboard`:
//! the one in `RATTLEBOARD_BIN`, or else the installed one.

use core::prelude::v1::test;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use gpui_kit::component::Root;
use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::*;
use rattleboard_client::Task;
use serde_json::Value;

use crate::desk::Desk;

struct Stage<'a> {
    store: PathBuf,
    window: AnyWindowHandle,
    desk: Entity<Desk>,
    cx: &'a mut TestAppContext,
}

impl Stage<'_> {
    fn new<'a>(name: &str, lines: &[&[&str]], cx: &'a mut TestAppContext) -> Stage<'a> {
        let folder =
            std::env::temp_dir().join(format!("rattleboard-desktop-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let store = folder.join("board");
        for line in lines {
            run(&store, line);
        }
        cx.update(gpui_kit::init);
        cx.update(crate::bind_keys);
        cx.executor().allow_parking();
        let mut desk = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| {
                Desk::new(
                    rattleboard_client::program(),
                    Some(store.clone()),
                    window,
                    cx,
                )
            });
            desk = Some(view.clone());
            Root::new(view, window, cx)
        });
        let mut stage = Stage {
            store,
            window: window.into(),
            desk: desk.unwrap(),
            cx,
        };
        stage.wait(|desk, _| desk.is_loaded);
        stage
    }

    /// Lets the server's answers in until `ready`.
    fn wait(&mut self, ready: impl Fn(&Desk, &App) -> bool) {
        for _ in 0..500 {
            self.cx.run_until_parked();
            if self.desk.read_with(self.cx, |desk, cx| ready(desk, cx)) {
                self.window(|window, cx| window.render_frame(cx));
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("it didn't happen in 5 seconds");
    }

    fn window<R>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = self
            .cx
            .update_window(self.window, |_, window, cx| act(window, cx))
            .unwrap();
        self.cx.run_until_parked();
        result
    }

    fn drag(&mut self, from: &'static str, to: &'static str) {
        self.window(|window, cx| {
            window.render_frame(cx);
            let start = window.find(from).bounds().center();
            let end = window.find(to).bounds().center();
            window.pointer_down(start, MouseButton::Left, cx);
            window.pointer_move(start + point(px(8.), px(8.)), Some(MouseButton::Left), cx);
            window.pointer_move(end, Some(MouseButton::Left), cx);
            window.pointer_up(end, MouseButton::Left, cx);
        });
    }

    /// The titles in a lane of the chosen project, in order.
    fn titles(desk: &Desk, lane: &str) -> Vec<String> {
        let lanes = desk.board.lanes_of(desk.project_id.as_deref().unwrap());
        let lane = lanes.into_iter().find(|it| it.name == lane).unwrap();
        desk.board
            .tasks_in(&lane.id)
            .iter()
            .map(|task| task.title.clone())
            .collect()
    }
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.store.parent().unwrap());
    }
}

/// The command line, as an agent would change the board.
fn run(store: &Path, args: &[&str]) -> Value {
    let done = Command::new(rattleboard_client::program())
        .arg("--store")
        .arg(store)
        .args(args)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    serde_json::from_slice(&done.stdout).unwrap()
}

const WEB: &[&str] = &["project-add", "Website", "--key", "WEB"];

#[gpui_kit::test]
fn an_empty_board_gets_a_project_and_tasks(cx: &mut TestAppContext) {
    let mut stage = Stage::new("empty", &[&["project-add", "Old"]], cx);
    stage.window(|window, cx| {
        window.click("new-project", cx);
        window.input("Web Shop", cx);
        window.press("enter", cx);
    });
    stage.wait(|desk, _| {
        desk.project()
            .is_some_and(|project| project.name == "Web Shop")
    });
    stage.window(|window, cx| {
        window.press("escape", cx);
        window.press("ctrl-n", cx);
        window.input("Größe ändern", cx);
        window.press("enter", cx);
    });
    stage.wait(|desk, _| desk.board.tasks.len() == 1);
    assert_eq!(
        stage
            .desk
            .read_with(stage.cx, |desk, _| Stage::titles(desk, "To Do")),
        ["Größe ändern"]
    );
    stage.window(|window, cx| {
        window.click("add-In Progress", cx);
        window.input("Next", cx);
        window.press("enter", cx);
    });
    stage.wait(|desk, _| Stage::titles(desk, "In Progress") == ["Next"]);
}

#[gpui_kit::test]
fn cards_are_dragged_to_a_place_or_a_lane(cx: &mut TestAppContext) {
    let lines: &[&[&str]] = &[
        WEB,
        &["add", "WEB", "a"],
        &["add", "WEB", "b"],
        &["add", "WEB", "c"],
    ];
    let mut stage = Stage::new("drag", lines, cx);
    stage.drag("card-WEB-3", "card-WEB-1");
    stage.wait(|desk, _| Stage::titles(desk, "To Do") == ["c", "a", "b"]);
    stage.drag("card-WEB-3", "lane-Done");
    stage.wait(|desk, _| Stage::titles(desk, "Done") == ["c"]);
    // On itself nothing happens, also not a click.
    stage.drag("card-WEB-1", "card-WEB-1");
    stage.drag("card-WEB-2", "card-WEB-3");
    stage.wait(|desk, _| Stage::titles(desk, "Done") == ["b", "c"]);
    assert_eq!(
        stage
            .desk
            .read_with(stage.cx, |desk, _| Stage::titles(desk, "To Do")),
        ["a"]
    );
    assert_eq!(run(&stage.store, &["show", "WEB-2"])["status"], "done");
}

#[gpui_kit::test]
fn typing_is_saved_and_an_agents_change_isnt_lost(cx: &mut TestAppContext) {
    let mut stage = Stage::new(
        "typing",
        &[
            WEB,
            &["add", "WEB", "a", "--notes", "old"],
            &["add", "WEB", "b"],
        ],
        cx,
    );
    stage.window(|window, cx| window.click("card-WEB-1", cx));
    let notes = stage.desk.read_with(stage.cx, |desk, _| {
        desk.panel.as_ref().unwrap().notes.clone()
    });

    // An agent's change shows up in a field that nobody types in.
    run(&stage.store, &["edit", "WEB-1", "--notes", "agent"]);
    stage.wait(|desk, cx| desk.panel.as_ref().unwrap().notes.read(cx).value() == "agent");

    let type_notes = |stage: &mut Stage, text: &'static str| {
        stage.window(|window, cx| {
            notes.update(cx, |notes, cx| notes.focus(window, cx));
            window.render_frame(cx);
            window.press("ctrl-a", cx);
            window.input(text, cx);
        });
    };
    type_notes(&mut stage, "mine");
    stage.cx.executor().advance_clock(Duration::from_secs(1));
    stage.wait(|desk, _| desk.board.task_named("WEB-1").unwrap().notes == "mine");

    // Both at once: nothing is saved over the agent's text until someone chooses.
    type_notes(&mut stage, "mine again");
    run(&stage.store, &["edit", "WEB-1", "--notes", "agent again"]);
    stage.wait(|desk, _| desk.panel.as_ref().unwrap().drafts.notes.theirs.is_some());
    stage.cx.executor().advance_clock(Duration::from_secs(1));
    stage.cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        run(&stage.store, &["show", "WEB-1"])["notes"],
        "agent again"
    );
    stage.window(|window, cx| {
        window.render_frame(cx);
        window.click("keep-mine", cx);
    });
    stage.wait(|desk, _| desk.board.task_named("WEB-1").unwrap().notes == "mine again");

    // Another task: what was typed last is saved on the way.
    type_notes(&mut stage, "last words");
    stage.window(|window, cx| window.click("card-WEB-2", cx));
    stage.wait(|desk, _| desk.board.task_named("WEB-1").unwrap().notes == "last words");
    stage.window(|window, cx| window.press("escape", cx));
    stage.wait(|desk, _| desk.panel.is_none());
}

#[gpui_kit::test]
fn closing_the_app_saves_what_was_typed_last(cx: &mut TestAppContext) {
    let mut stage = Stage::new("closing", &[WEB, &["add", "WEB", "a"]], cx);
    stage.window(|window, cx| window.click("card-WEB-1", cx));
    let panel = stage.desk.read_with(stage.cx, |desk, _| {
        let panel = desk.panel.as_ref().unwrap();
        (panel.title.clone(), panel.notes.clone())
    });
    stage.window(|window, cx| {
        panel.0.update(cx, |title, cx| title.focus(window, cx));
        window.render_frame(cx);
        window.input("b", cx);
        panel.1.update(cx, |notes, cx| notes.focus(window, cx));
        window.render_frame(cx);
        window.input("last words", cx);
    });
    // Focusing a field from code leaves its cursor at the start, so it is "ba".
    stage.cx.quit();
    let saved = run(&stage.store, &["show", "WEB-1"]);
    assert_eq!(
        (saved["title"].as_str(), saved["notes"].as_str()),
        (Some("ba"), Some("last words"))
    );
}

#[gpui_kit::test]
fn the_panel_changes_a_tasks_fields(cx: &mut TestAppContext) {
    let lines: &[&[&str]] = &[WEB, &["label-add", "WEB", "UI"], &["add", "WEB", "a"]];
    let mut stage = Stage::new("fields", lines, cx);
    stage.window(|window, cx| window.click("card-WEB-1", cx));
    let mut choose = |button: &'static str, downs: usize, done: fn(&Task) -> bool| {
        stage.window(|window, cx| window.click(button, cx));
        stage.window(|window, cx| {
            window.render_frame(cx);
            for _ in 0..downs {
                window.press("down", cx);
            }
            window.press("enter", cx);
        });
        stage.wait(|desk, _| done(desk.board.task_named("WEB-1").unwrap()));
    };
    choose("priority", 1, |task| task.priority == "urgent");
    choose("kind", 2, |task| task.kind == "bug");
    choose("lane", 4, |task| task.status == "done");
    choose("labels", 1, |task| task.label_ids.len() == 1);
    choose("labels", 1, |task| task.label_ids.is_empty());
    let type_due = |stage: &mut Stage, text: &'static str| {
        stage.window(|window, cx| {
            window.click("due", cx);
            window.press("ctrl-a", cx);
            window.input(text, cx);
            window.press("enter", cx);
        });
    };
    type_due(&mut stage, "someday");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(run(&stage.store, &["show", "WEB-1"])["due"], Value::Null);
    type_due(&mut stage, "2027-02-28");
    stage.wait(|desk, _| {
        desk.board.task_named("WEB-1").unwrap().due_date.as_deref() == Some("2027-02-28")
    });
    stage.window(|window, cx| window.click("archive", cx));
    stage.wait(|desk, _| {
        desk.board
            .task_named("WEB-1")
            .unwrap()
            .archived_at
            .is_some()
    });
    assert!(
        stage
            .desk
            .read_with(stage.cx, |desk, _| Stage::titles(desk, "Done").is_empty())
    );
    stage.window(|window, cx| window.click("archive", cx));
    stage.wait(|desk, _| Stage::titles(desk, "Done") == ["a"]);
}

#[gpui_kit::test]
fn a_search_finds_tasks_of_all_projects(cx: &mut TestAppContext) {
    let lines: &[&[&str]] = &[
        WEB,
        &["project-add", "App", "--key", "APP"],
        &["add", "WEB", "Login page"],
        &["add", "APP", "Fix login"],
    ];
    let mut stage = Stage::new("search", lines, cx);
    stage.window(|window, cx| {
        window.press("ctrl-f", cx);
        window.input("login", cx);
    });
    stage.wait(|desk, _| {
        desk.found
            .as_ref()
            .is_some_and(|found| found.tasks.len() == 2)
    });
    stage.window(|window, cx| window.click("card-APP-1", cx));
    stage.wait(|desk, _| desk.project().unwrap().key == "APP" && desk.panel.is_some());
    stage.window(|window, cx| {
        window.press("escape", cx);
        window.press("escape", cx);
    });
    stage.wait(|desk, _| desk.found.is_none() && desk.panel.is_none());
}

#[gpui_kit::test]
fn the_board_comes_back_after_the_server_was_lost(cx: &mut TestAppContext) {
    let mut stage = Stage::new("lost", &[WEB, &["add", "WEB", "a"]], cx);
    let whole = std::fs::read(&stage.store).unwrap();
    std::fs::write(&stage.store, [whole.as_slice(), b"{\"x\n"].concat()).unwrap();
    stage.wait(|desk, _| {
        desk.problem
            .as_ref()
            .is_some_and(|problem| problem.contains("is damaged"))
    });
    assert_eq!(
        stage
            .desk
            .read_with(stage.cx, |desk, _| Stage::titles(desk, "To Do")),
        ["a"]
    );
    std::fs::write(&stage.store, whole).unwrap();
    stage.wait(|desk, _| desk.problem.is_none());
}
