//! Runs the real `rattleboard`: the one in `RATTLEBOARD_BIN`, or else on the PATH.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_channel::Receiver;
use rattleboard_client::{Board, Client, Event};
use serde_json::{Value, json};

fn program() -> PathBuf {
    std::env::var_os("RATTLEBOARD_BIN").map_or("rattleboard".into(), PathBuf::from)
}

fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // `serve` only makes a board at the default path.
    let made = std::process::Command::new(program())
        .args([
            "--store",
            folder.join("board").to_str().unwrap(),
            "project-add",
            "Website",
            "--key",
            "WEB",
        ])
        .output()
        .unwrap();
    assert!(made.status.success());
    folder
}

fn wait<T>(channel: &Receiver<T>) -> T {
    for _ in 0..500 {
        if let Ok(value) = channel.try_recv() {
            return value;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("nothing came in 5 seconds");
}

fn board(client: &mut Client) -> Board {
    serde_json::from_value(wait(&client.call("get_board", json!({}))).unwrap()).unwrap()
}

#[test]
fn calls_are_answered_and_changes_are_seen_by_others() {
    let folder = folder("calls");
    let store = folder.join("board");
    let (mut one, one_events) = Client::start(&program(), Some(&store)).unwrap();
    let (mut two, two_events) = Client::start(&program(), Some(&store)).unwrap();
    wait(&two.call("get_board", json!({}))).unwrap();

    let first = one.call(
        "create_task",
        json!({ "project": "WEB", "title": "Ünï \"a\"\nb" }),
    );
    let second = one.call("create_task", json!({ "project": "nope", "title": "b" }));
    assert!(wait(&second).unwrap_err().contains("nope"));
    assert_eq!(wait(&first).unwrap()["id"], "WEB-1");
    assert_eq!(wait(&one_events), Event::Changed);
    assert_eq!(wait(&two_events), Event::Changed);

    let board = board(&mut two);
    let task = board.task_named("WEB-1").unwrap();
    assert_eq!(
        (board.name_of(task), board.open_count(&task.project_id)),
        ("WEB-1".to_string(), 1)
    );
    assert_eq!(board.lanes_of(&task.project_id)[1].name, "To Do");
    assert_eq!(board.tasks_in(&task.lane_id), [task]);
}

#[test]
fn finishing_saves_what_was_sent() {
    let folder = folder("finishing");
    let store = folder.join("board");
    let (mut client, events) = Client::start(&program(), Some(&store)).unwrap();
    for title in ["a", "b", "c"] {
        let _ = client.call("create_task", json!({ "project": "WEB", "title": title }));
    }
    client.finish();
    let last = std::iter::from_fn(|| events.try_recv().ok()).last();
    assert!(matches!(last, Some(Event::Closed(_))));
    assert!(wait(&client.call("get_board", json!({}))).is_err());
    let (mut client, _events) = Client::start(&program(), Some(&store)).unwrap();
    assert_eq!(board(&mut client).tasks.len(), 3);
}

#[test]
fn a_server_that_cant_start_says_why() {
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-board");
    let (mut client, events) = Client::start(&program(), Some(&missing)).unwrap();
    let Event::Closed(reason) = wait(&events) else {
        panic!()
    };
    assert!(reason.contains("No Rattleboard data at"), "{reason}");
    assert!(wait(&client.call("get_board", Value::Null)).is_err());
    assert!(Client::start(Path::new("/nonexistent"), None).is_err());

    // Something else by that name.
    let (_client, events) = Client::start(Path::new("/usr/bin/echo"), None).unwrap();
    let Event::Closed(reason) = wait(&events) else {
        panic!()
    };
    assert!(reason.contains("It said: serve"), "{reason}");
}
