//! Runs the same random session on OpenBoard's core and on the Rattle core behind the crate that
//! stands in for it, and compares every answer and the whole board after each step.
//!
//!     RATTLEBOARD_BIN=… cargo run --release -- SESSIONS STEPS [FIRST SEED]

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

/// The same numbers on both sides, whatever each does with them.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % sides.max(1) as u64) as usize
    }

    fn pick<T: Clone>(&mut self, from: &[T]) -> Option<T> {
        let at = self.roll(from.len());
        from.get(at).cloned()
    }

    fn text(&mut self) -> String {
        const TEXTS: [&str; 14] = [
            "",
            "  ",
            "Login page",
            "fix login",
            "Größe ändern",
            "a\nb \"c\" \\",
            "日本語 task",
            " padded ",
            "WEB",
            "web shop",
            "Checkout",
            "x",
            "search me",
            "Done",
        ];
        TEXTS[self.roll(TEXTS.len())].to_string()
    }
}

/// Row ids and times differ between the two, so ids become numbers by when they were first seen, and
/// times only say whether there is one.
#[derive(Default)]
struct Names(HashMap<String, usize>);

impl Names {
    fn plain(&mut self, value: Value) -> Value {
        match value {
            Value::Array(items) => items.into_iter().map(|item| self.plain(item)).collect(),
            Value::Object(fields) => {
                let mut plain = serde_json::Map::new();
                for (name, value) in fields {
                    let value = match name.as_str() {
                        "created_at" | "completed_at" | "archived_at" | "at" => {
                            json!(!value.is_null())
                        }
                        "exported_at" | "seq" => continue,
                        "label_ids" => {
                            let mut ids = self.plain(value);
                            ids.as_array_mut()
                                .unwrap()
                                .sort_by_cached_key(Value::to_string);
                            ids
                        }
                        _ => self.plain(value),
                    };
                    plain.insert(name, value);
                }
                Value::Object(plain)
            }
            Value::String(text) => {
                // Only the original says where in bad JSON it stopped.
                let text = match text.split_once(" at line ") {
                    Some((before, _)) => format!("{before})."),
                    None => text,
                };
                let text = text.replace(
                    "Link a local Git repository in Project Settings first.",
                    "Link the project to a local Git repository first.",
                );
                Value::String(self.shorten(text))
            }
            other => other,
        }
    }

    fn shorten(&mut self, text: String) -> String {
        let is_id = |part: &str| {
            part.len() == 36
                && part.bytes().enumerate().all(|(at, byte)| match at {
                    8 | 13 | 18 | 23 => byte == b'-',
                    _ => byte.is_ascii_hexdigit(),
                })
        };
        let mut short = text.clone();
        for part in text
            .split(|c: char| !c.is_ascii_hexdigit() && c != '-')
            .filter(|part| is_id(part))
        {
            let next = self.0.len();
            let number = *self.0.entry(part.to_string()).or_insert(next);
            short = short.replace(part, &format!("#{number}"));
        }
        short
    }
}

macro_rules! side {
    ($side:ident, $core:ident) => {
        mod $side {
            use super::*;
            use ::$core::*;

            pub struct Side {
                pub store: std::sync::Arc<ProjectStore>,
                pub dice: Dice,
                pub names: Names,
                saved: Option<String>,
                claim: fn(&ProjectStore, &str, &TaskItem, &Project),
                path: PathBuf,
            }

            fn show<T: serde::Serialize>(answer: Result<T, CoreError>) -> Value {
                match answer {
                    Ok(value) => serde_json::to_value(value).unwrap(),
                    Err(error) => json!({ "error": error.to_string() }),
                }
            }

            /// Tasks are only in order within their lanes; between lanes it is left to chance.
            fn by_lane(store: &ProjectStore, project_id: &str) -> Vec<TaskItem> {
                let lanes = store.lanes(project_id.to_string()).unwrap();
                let mut tasks = store.tasks(project_id.to_string()).unwrap();
                tasks.sort_by_key(|task| (lanes.iter().position(|lane| lane.id == task.lane_id), task.sort_order));
                tasks
            }

            impl Side {
                pub fn new(path: PathBuf, seed: u64, claim: fn(&ProjectStore, &str, &TaskItem, &Project)) -> Side {
                    let store = ProjectStore::open(path.to_string_lossy().into_owned()).unwrap();
                    Side { store, dice: Dice(seed), names: Names::default(), saved: None, claim, path }
                }

                /// One change, by chance. Gives its name and its answer.
                pub fn step(&mut self, repository: &str) -> (&'static str, Value) {
                    let (s, d) = (&self.store, &mut self.dice);
                    let projects = s.projects(true).unwrap();
                    let kind = if projects.is_empty() { 0 } else { d.roll(46) };
                    let project = d.pick(&projects);
                    let pid = project.as_ref().map(|p| p.id.clone()).unwrap_or_default();
                    let lanes = s.lanes(pid.clone()).unwrap();
                    let lane = d.pick(&lanes).map(|lane| lane.id).unwrap_or("no lane".into());
                    let other_lane = d.pick(&lanes).map(|lane| lane.id).unwrap_or("no lane".into());
                    let labels = s.labels(pid.clone()).unwrap();
                    let modules = s.modules(pid.clone()).unwrap();
                    let mut tasks = by_lane(s, &pid);
                    if d.roll(4) == 0 {
                        tasks.extend(s.archived_tasks(pid.clone()).unwrap());
                    }
                    let task = d.pick(&tasks);
                    let tid = task.as_ref().map(|task| task.id.clone()).unwrap_or("no task".into());
                    let status = d
                        .pick(&[TaskStatus::Backlog, TaskStatus::Todo, TaskStatus::Doing, TaskStatus::Done])
                        .unwrap();
                    let colors = d
                        .pick(&[vec![], vec!["#ff00aa".to_string()], vec!["red".to_string()], vec!["#123456".to_string(); 4]])
                        .unwrap();
                    let mode = d.pick(&[ThemeMode::Auto, ThemeMode::Light, ThemeMode::Dark]).unwrap();
                    let amount = d.roll(300) as i64 - 100;
                    let color = d.pick(&["", "blue", " pink ", "#112233"]).unwrap().to_string();
                    let index = d.roll(6) as u32;
                    let text = d.text();
                    let pin_kind = d.pick(&[PinKind::Task, PinKind::Module]).unwrap();
                    let pin_item = match pin_kind {
                        PinKind::Task => tid.clone(),
                        _ => d.pick(&modules).map(|module| module.id).unwrap_or("no module".into()),
                    };
                    match kind {
                        0 | 1 => {
                            let key = d.pick(&["", "", "WEB", "app", "TOOLONG", "1A"]).unwrap().to_string();
                            let draft = NewProject {
                                name: text, key, icon: d.text(), color, theme_colors: colors, theme_mode: mode,
                                theme_intensity: amount, theme_grain: -amount,
                            };
                            ("create_project_from", show(s.create_project_from(draft)))
                        }
                        2 | 3 => {
                            let mut project = project.unwrap();
                            match d.roll(5) {
                                0 => project.name = text,
                                1 => project.key = d.pick(&["WEB", "new", "", "Ü"]).unwrap().to_string(),
                                2 => (project.icon, project.color) = (d.text(), color),
                                3 => (project.theme_colors, project.theme_mode) = (colors, mode),
                                _ => (project.theme_intensity, project.theme_grain, project.notes) = (amount, amount, text),
                            }
                            ("update_project", show(s.update_project(project)))
                        }
                        4 => ("move_project", show(s.move_project(pid, index))),
                        5 => ("set_project_archived", show(s.set_project_archived(pid, d.roll(3) == 0))),
                        6 if d.roll(4) == 0 => ("delete_project", show(s.delete_project(pid))),
                        7 | 8 => ("create_lane", show(s.create_lane(pid, text, status))),
                        9 => ("rename_lane", show(s.rename_lane(lane, text))),
                        10 => ("set_lane_status", show(s.set_lane_status(lane, status))),
                        11 => ("move_lane", show(s.move_lane(lane, index))),
                        12 => ("delete_lane", show(s.delete_lane(lane, other_lane))),
                        13 | 14 => ("create_label", show(s.create_label(pid, text, color))),
                        15 => match d.pick(&labels) {
                            Some(label) => ("update_label", show(s.update_label(TaskLabel { name: text, color, ..label }))),
                            None => ("delete_label", show(s.delete_label("no label".into()))),
                        },
                        16 if d.roll(2) == 0 => match d.pick(&labels) {
                            Some(label) => ("delete_label", show(s.delete_label(label.id))),
                            None => ("none", Value::Null),
                        },
                        17 | 18 => ("create_module", show(s.create_module(pid, text, d.text()))),
                        19 => match d.pick(&modules) {
                            Some(module) => {
                                ("update_module", show(s.update_module(Module { name: text, description: d.text(), ..module })))
                            }
                            None => ("delete_module", show(s.delete_module("no module".into()))),
                        },
                        20 if d.roll(2) == 0 => match d.pick(&modules) {
                            Some(module) => ("delete_module", show(s.delete_module(module.id))),
                            None => ("none", Value::Null),
                        },
                        21..=25 => ("create_task", show(s.create_task(lane, text, d.roll(2) == 0))),
                        26..=29 => {
                            let Some(base) = task else { return ("none", Value::Null) };
                            let mut edited = base.clone();
                            match d.roll(6) {
                                0 => edited.title = text,
                                1 => edited.notes = text,
                                2 => edited.priority = d.pick(&[Priority::NoPriority, Priority::Low, Priority::Urgent]).unwrap(),
                                3 => edited.due_date = d.pick(&[None, Some("2027-02-28"), Some("2027-02-30"), Some("x")]).unwrap().map(str::to_string),
                                4 => edited.kind = d.pick(&[TaskKind::Task, TaskKind::Bug, TaskKind::Improvement]).unwrap(),
                                _ => edited.module_id = d.pick(&modules).map(|module| module.id),
                            }
                            if d.roll(2) == 0 {
                                return ("update_task", show(s.update_task(edited)));
                            }
                            // Someone else changed it since the editor opened.
                            let _ = s.update_task(TaskItem { notes: d.text(), priority: Priority::High, ..base.clone() });
                            ("update_task_from", show(s.update_task_from(base, edited)))
                        }
                        30 => {
                            let mut ids: Vec<String> = labels.iter().map(|label| label.id.clone()).collect();
                            ids.retain(|_| d.roll(2) == 0);
                            ("set_task_labels", show(s.set_task_labels(tid, ids)))
                        }
                        31 | 32 => ("move_task", show(s.move_task(tid, lane, index))),
                        33 => ("set_task_status", show(s.set_task_status(tid, status))),
                        34 => ("archive_task", show(s.archive_task(tid))),
                        35 => {
                            let archived = s.archived_tasks(pid).unwrap();
                            let id = d.pick(&archived).map(|task| task.id).unwrap_or(tid);
                            ("restore_task", show(s.restore_task(id)))
                        }
                        36 if d.roll(2) == 0 => ("delete_task", show(s.delete_task(tid))),
                        37 => {
                            let (Some(task), Some(project)) = (task, project) else { return ("none", Value::Null) };
                            (self.claim)(s, &self.path.to_string_lossy(), &task, &project);
                            ("claim", Value::Null)
                        }
                        38 => {
                            let agent = d.pick(&[None, Some("claude"), Some("codex"), Some("")]).unwrap().map(str::to_string);
                            ("release_task", show(s.release_task(tid, agent, None)))
                        }
                        39 => ("pin_item", show(s.pin_item(pin_kind, pin_item))),
                        40 => ("unpin_item", show(s.unpin_item(pin_kind, pin_item))),
                        41 => {
                            let pins = s.pins(pid).unwrap();
                            let id = d.pick(&pins).map(|pin| pin.id).unwrap_or("no pin".into());
                            ("move_pin", show(s.move_pin(id, index)))
                        }
                        42 => {
                            let link = d.pick(&[LinkKind::Blocks, LinkKind::Relates, LinkKind::Evidence]).unwrap();
                            let target = d.pick(&tasks).map(|task| task.id).filter(|_| d.roll(4) != 0);
                            let reference = Some(text).filter(|_| target.is_none());
                            ("create_item_link", show(s.create_item_link(tid, link, target, reference)))
                        }
                        43 => {
                            let links = s.item_links(None).unwrap();
                            let id = d.pick(&links).map(|link| link.id).unwrap_or("no link".into());
                            ("delete_item_link", show(s.delete_item_link(id)))
                        }
                        44 if d.roll(3) == 0 && project.is_some() => {
                            let mut project = project.unwrap();
                            project.name = text.clone();
                            project.key = d.pick(&[project.key.clone(), "NEW".into()]).unwrap();
                            let mut labels = s.labels(d.pick(&[pid.clone(), project.id.clone()]).unwrap()).unwrap();
                            labels.iter_mut().for_each(|label| label.color = color.clone());
                            let label = d.pick(&["".to_string(), text]).unwrap();
                            let path = d.pick(&[None, Some(repository.to_string()), Some("/nowhere".into())]).unwrap();
                            ("save_project_settings", show(s.save_project_settings(project, labels, label, color, path)))
                        }
                        44 => {
                            let path = d.pick(&[None, Some(repository.to_string()), Some("/nowhere".into())]).unwrap();
                            let linked = show(s.set_project_repository(pid.clone(), path));
                            let commit = d.pick(&["b682b3f", " b682b3f ", "ffffffff", "HEAD", ""]).unwrap().to_string();
                            let resolved = s.resolve_commit(pid.clone(), commit.clone()).map(|it| json!([it.id, it.timestamp]));
                            let details = s
                                .commit_details(pid.clone(), commit.trim().to_string())
                                .map(|it| json!([it.id, it.repository, it.text, it.github_url]));
                            let path = s.project_repository(pid);
                            ("repository", json!([linked, show(resolved), show(details), show(path)]))
                        }
                        45 => {
                            if d.roll(2) == 0 {
                                let project = s.export_project_json(pid);
                                let answer = project.map(|text| serde_json::from_str::<Value>(&text).unwrap());
                                self.saved = Some(s.export_json().unwrap());
                                return ("export", show(answer));
                            }
                            // Merging an older file gives lanes and tasks that share a place, which is left to
                            // chance too. So that is only done with what is there already.
                            let mode = if d.roll(3) == 0 { ImportMode::Replace } else { ImportMode::Merge };
                            if mode == ImportMode::Merge {
                                self.saved = Some(s.export_json().unwrap());
                            }
                            let text = self.saved.clone().unwrap_or("{}".into());
                            ("import_json", show(s.import_json(text, mode)))
                        }
                        _ => ("none", Value::Null),
                    }
                }

                /// Everything the app can see.
                pub fn board(&mut self) -> Value {
                    let (s, d) = (&self.store, &mut self.dice);
                    let mut all = BTreeMap::new();
                    let projects = s.projects(true).unwrap();
                    for (at, project) in projects.iter().enumerate() {
                        let id = || project.id.clone();
                        let tasks = by_lane(s, &project.id);
                        let history: Vec<Value> = tasks.iter().map(|task| show(s.task_history(task.id.clone()))).collect();
                        let one = tasks.first().map(|task| show(s.task(task.id.clone())));
                        all.insert(format!("{at}"), json!({
                            "lanes": show(s.lanes(id())), "labels": show(s.labels(id())), "modules": show(s.modules(id())),
                            "tasks": show(Ok(tasks)), "archived": show(s.archived_tasks(id())), "pins": show(s.pins(id())),
                            "history": history, "task": one, "blocked": amount(show(s.blocked_task_ids(Some(id())))),
                        }));
                    }
                    all.insert("projects".into(), show(Ok(projects)));
                    all.insert("active".into(), show(s.projects(false)));
                    all.insert("links".into(), show(s.item_links(None)));
                    let found = s.search(d.text(), 1 + d.roll(12) as u32).unwrap();
                    all.insert("search".into(), json!([found.projects, found.tasks, found.modules]));
                    self.names.plain(json!(all))
                }
            }

            /// For ids that come sorted, and so in another order on each side.
            fn amount(ids: Value) -> Value {
                json!(ids.as_array().map(|ids| ids.len()))
            }
        }
    };
}

side!(their_side, original);
side!(our_side, ours);

fn claim_original(
    store: &::original::ProjectStore,
    _: &str,
    task: &::original::TaskItem,
    _: &::original::Project,
) {
    // As the command signs it.
    store.set_actor("cli");
    let _ = store.claim_task(task.id.clone(), "claude".into(), None, false);
    store.set_actor("");
}

/// The app never claims, so an agent does it from outside.
fn claim_ours(
    _: &::ours::ProjectStore,
    path: &str,
    task: &::ours::TaskItem,
    project: &::ours::Project,
) {
    let name = format!("{}-{}", project.key, task.number);
    let program = std::env::var("RATTLEBOARD_BIN").unwrap();
    let _ = Command::new(program)
        .args(["--store", path, "claim", &name, "--agent", "claude"])
        .output()
        .unwrap();
}

fn session(seed: u64, steps: usize, repository: &str) -> BTreeMap<&'static str, [usize; 2]> {
    let folder =
        std::env::temp_dir().join(format!("rattleboard-compare-{}-{seed}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("ours.jsonl");
    // `serve` only makes the default board, so the command makes this one.
    let program = std::env::var("RATTLEBOARD_BIN")
        .expect("RATTLEBOARD_BIN says which rattleboard to compare");
    let made = Command::new(program)
        .args(["--store", path.to_str().unwrap(), "project-add", "First"])
        .output()
        .unwrap();
    assert!(made.status.success());
    let mut original = their_side::Side::new(folder.join("original.sqlite"), seed, claim_original);
    let mut ours = our_side::Side::new(path, seed, claim_ours);
    let first = ours.store.projects(true).unwrap().remove(0).id;
    ours.store.delete_project(first).unwrap();
    let mut counts: BTreeMap<&'static str, [usize; 2]> = BTreeMap::new();
    for step in 0..steps {
        // Search puts the newest first, so no two steps may share a millisecond.
        std::thread::sleep(Duration::from_millis(2));
        let (name, theirs) = original.step(repository);
        let (our_name, answer) = ours.step(repository);
        let mut theirs = original.names.plain(theirs);
        let mut answer = ours.names.plain(answer);
        if name == "export" {
            // A file's rows are sorted by ids, which differ.
            for file in [&mut theirs, &mut answer] {
                let lists = file
                    .as_object_mut()
                    .into_iter()
                    .flat_map(|file| file.values_mut());
                lists
                    .filter_map(Value::as_array_mut)
                    .for_each(|rows| rows.sort_by_cached_key(Value::to_string));
            }
        }
        assert_eq!(name, our_name, "seed {seed}, step {step}");
        differ(seed, step, name, &theirs, &answer);
        counts.entry(name).or_default()[theirs.to_string().contains("\"error\"") as usize] += 1;
        differ(seed, step, name, &original.board(), &ours.board());
    }
    let _ = std::fs::remove_dir_all(Path::new(&folder));
    counts
}

fn differ(seed: u64, step: usize, name: &str, theirs: &Value, ours: &Value) {
    if theirs == ours {
        return;
    }
    let (mut a, mut b, mut place) = (theirs, ours, String::new());
    loop {
        let next = match (a, b) {
            (Value::Object(x), Value::Object(y)) => x
                .iter()
                .find(|(key, value)| y.get(*key) != Some(value))
                .map(|(key, value)| (key.clone(), value, y.get(key).unwrap_or(&Value::Null))),
            (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
                .iter()
                .zip(y)
                .position(|(x, y)| x != y)
                .map(|at| (at.to_string(), &x[at], &y[at])),
            _ => None,
        };
        let Some((key, x, y)) = next else { break };
        place = format!("{place}/{key}");
        (a, b) = (x, y);
    }
    panic!("seed {seed}, step {step}, {name}, at {place}\n  original: {a}\n  ours:     {b}");
}

fn main() {
    let numbers: Vec<u64> = std::env::args()
        .skip(1)
        .map(|arg| arg.parse().expect("a number"))
        .collect();
    let (sessions, steps) = (numbers[0], numbers[1] as usize);
    let first = numbers.get(2).copied().unwrap_or(1);
    // Not this one: the original refuses commits made in UTC.
    let repository = std::env::current_dir()
        .unwrap()
        .join("../../vendor/openboard")
        .canonicalize()
        .unwrap();
    let repository = repository.to_str().unwrap();
    let mut counts: BTreeMap<&'static str, [usize; 2]> = BTreeMap::new();
    let mut failed = 0;
    std::thread::scope(|scope| {
        let runs: Vec<_> = (first..first + sessions)
            .map(|seed| scope.spawn(move || session(seed, steps, repository)))
            .collect();
        for run in runs {
            match run.join() {
                Ok(run) => run.into_iter().for_each(|(name, [good, bad])| {
                    let count = counts.entry(name).or_default();
                    count[0] += good;
                    count[1] += bad;
                }),
                Err(_) => failed += 1,
            }
        }
    });
    let line = |(name, [good, bad]): (&&str, &[usize; 2])| format!("{name} {good}+{bad}");
    println!(
        "Done + refused: {}",
        counts.iter().map(line).collect::<Vec<_>>().join(", ")
    );
    println!("{sessions} sessions of {steps} steps, {failed} with a difference");
    std::process::exit((failed > 0) as i32);
}
