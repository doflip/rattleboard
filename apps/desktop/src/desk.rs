//! The window's state, and everything that talks to the board. The other files only draw it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme, Sizable, WindowExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use rattleboard_client::{Board, Client, Event, Lane, Project, Task};
use serde_json::{Value, json};

use crate::panel::Panel;

actions!(rattleboard, [NewTask, Search, Close]);

pub const CONTEXT: &str = "Rattleboard";
/// How long to wait before starting the server again after it ended.
const RESTART_AFTER: Duration = Duration::from_secs(2);

/// What the search found, for the words it looked for.
pub struct Found {
    /// The names of the tasks, like `WEB-12`, best first.
    pub tasks: Vec<String>,
}

pub struct Desk {
    program: PathBuf,
    store: Option<PathBuf>,
    client: Option<Client>,
    pub board: Board,
    /// Whether a board was ever read, so an empty one isn't shown before that.
    pub is_loaded: bool,
    is_loading: bool,
    /// Something changed while the board was being read.
    is_stale: bool,
    /// Why the board on screen may be out of date.
    pub problem: Option<String>,
    pub project_id: Option<String>,
    pub panel: Option<Panel>,
    pub found: Option<Found>,
    pub search: Entity<InputState>,
    new_task: Entity<InputState>,
    pub new_project: Entity<InputState>,
    /// Where the next new task goes, if not to the first To Do lane.
    new_task_lane: Option<String>,
    /// How many tasks a lane shows, if more than at first.
    pub shown: HashMap<String, usize>,
    pub focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Desk {
    pub fn new(
        program: PathBuf,
        store: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Desk {
        let input = |hint: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(hint))
        };
        let search = input("Search all projects", window, cx);
        let new_task = input("New task", window, cx);
        let new_project = input("New project", window, cx);
        let subscriptions = vec![
            cx.subscribe_in(&search, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.look_up(window, cx);
                }
            }),
            cx.subscribe_in(&new_task, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_task(window, cx);
                }
            }),
            cx.subscribe_in(&new_project, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_project(window, cx);
                }
            }),
            // Closing the window mustn't lose what was typed last.
            cx.on_app_quit(|this, cx| {
                this.save_drafts(cx);
                if let Some(client) = &mut this.client {
                    client.finish();
                }
                async {}
            }),
        ];
        let mut desk = Desk {
            program,
            store,
            client: None,
            board: Board::default(),
            is_loaded: false,
            is_loading: false,
            is_stale: false,
            problem: None,
            project_id: None,
            panel: None,
            found: None,
            search,
            new_task,
            new_project,
            new_task_lane: None,
            shown: HashMap::new(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        desk.focus.focus(window, cx);
        desk.connect(window, cx);
        desk
    }

    // The server

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (client, events) = match Client::start(&self.program, self.store.as_deref()) {
            Ok(started) => started,
            Err(error) => {
                self.lost(
                    format!("Couldn't start {}: {error}.", self.program.display()),
                    window,
                    cx,
                );
                return;
            }
        };
        self.client = Some(client);
        self.is_loading = false;
        self.load(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = events.recv().await {
                let handled = this.update_in(cx, |this, window, cx| match event {
                    Event::Changed { .. } => this.load(window, cx),
                    Event::Failed(reason) => {
                        this.problem = Some(reason);
                        cx.notify();
                    }
                    Event::Closed(reason) => this.lost(reason, window, cx),
                });
                if handled.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn lost(&mut self, reason: String, window: &mut Window, cx: &mut Context<Self>) {
        self.client = None;
        self.problem = Some(reason);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(RESTART_AFTER).await;
            let _ = this.update_in(cx, |this, window, cx| this.connect(window, cx));
        })
        .detach();
    }

    /// Reads the board again. Changes that come meanwhile are read once after it.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_loading {
            self.is_stale = true;
            return;
        }
        let Some(client) = &mut self.client else {
            return;
        };
        self.is_loading = true;
        self.is_stale = false;
        let answer = client.call("get_board", json!({}));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = answer.recv().await else {
                return;
            };
            let board = answer.and_then(|board| {
                serde_json::from_value::<Board>(board)
                    .map_err(|error| format!("The board can't be shown: {error}."))
            });
            let _ = this.update_in(cx, |this, window, cx| {
                this.is_loading = false;
                match board {
                    Ok(board) => this.show(board, window, cx),
                    Err(reason) => this.problem = Some(reason),
                }
                if this.is_stale {
                    this.load(window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn show(&mut self, board: Board, window: &mut Window, cx: &mut Context<Self>) {
        self.board = board;
        self.is_loaded = true;
        self.problem = None;
        let chosen = self
            .project_id
            .as_deref()
            .and_then(|id| self.board.project(id));
        if chosen.is_none_or(|project| project.archived) {
            self.project_id = self
                .board
                .active_projects()
                .first()
                .map(|project| project.id.clone());
        }
        if self
            .new_task_lane
            .as_ref()
            .is_some_and(|id| !self.board.lanes.iter().any(|lane| lane.id == *id))
        {
            self.set_new_task_lane(None, window, cx);
        }
        self.refresh_panel(window, cx);
        if self.found.is_some() {
            self.look_up(window, cx);
        }
    }

    /// Runs one call and shows its error, if it has one. The change itself arrives like anyone's.
    pub fn run(&mut self, name: &str, args: Value, window: &mut Window, cx: &mut Context<Self>) {
        self.ask(name, args, window, cx, |_, _, _, _| {});
    }

    /// Runs one call and passes on whether it worked. Shows its error too.
    pub fn ask(
        &mut self,
        name: &str,
        args: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Option<Value>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(client) = &mut self.client else {
            window.push_notification(
                Notification::error("The board isn't connected. Nothing was saved."),
                cx,
            );
            then(self, None, window, cx);
            return;
        };
        let answer = client.call(name, args);
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer
                .recv()
                .await
                .unwrap_or_else(|_| Err("The board's server ended.".to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                let answer = answer
                    .map_err(|error| window.push_notification(Notification::error(error), cx))
                    .ok();
                then(this, answer, window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Sends a call when there is no time left to wait for its answer.
    pub fn send(&mut self, name: &str, args: Value) {
        if let Some(client) = &mut self.client {
            let _ = client.call(name, args);
        }
    }

    // What the person does

    pub fn project(&self) -> Option<&Project> {
        self.board.project(self.project_id.as_deref()?)
    }

    pub fn choose_project(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_id.as_ref() != Some(&id) {
            self.close_panel(window, cx);
            self.set_new_task_lane(None, window, cx);
            self.project_id = Some(id);
        }
        self.clear_search(window, cx);
        cx.notify();
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.found = None;
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
    }

    fn look_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.search.read(cx).value();
        if words.trim().is_empty() {
            self.found = None;
            cx.notify();
            return;
        }
        let args = json!({ "query": words, "limit": 100 });
        self.ask(
            "search_tasks",
            args,
            window,
            cx,
            move |this, answer, _, cx| {
                // The answer to words that have changed since is of no use.
                if this.search.read(cx).value() != words {
                    return;
                }
                let names = |tasks: &Vec<Value>| {
                    tasks
                        .iter()
                        .filter_map(|task| Some(task["id"].as_str()?.to_string()))
                        .collect()
                };
                if let Some(tasks) = answer
                    .as_ref()
                    .and_then(|answer| answer.as_array())
                    .map(names)
                {
                    this.found = Some(Found { tasks });
                }
            },
        );
    }

    pub fn set_new_task_lane(
        &mut self,
        lane: Option<&Lane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_task_lane = lane.map(|lane| lane.id.clone());
        let hint = lane.map_or("New task".to_string(), |lane| {
            format!("New task in {}", lane.name)
        });
        self.new_task
            .update(cx, |input, cx| input.set_placeholder(hint, window, cx));
    }

    pub fn start_new_task(
        &mut self,
        lane: Option<&Lane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_new_task_lane(lane, window, cx);
        self.new_task
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn add_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.new_task.read(cx).value();
        let Some(project) = self.project().filter(|_| !title.trim().is_empty()) else {
            return;
        };
        let lane = self
            .board
            .lanes
            .iter()
            .find(|lane| Some(&lane.id) == self.new_task_lane.as_ref());
        let args = json!({
            "project": project.key,
            "title": title,
            "status": lane.map_or("", |lane| lane.name.as_str()),
        });
        self.ask(
            "create_task",
            args,
            window,
            cx,
            move |this, answer, window, cx| {
                // Leaves it there to correct if it was refused, or if someone types on already.
                if answer.is_some() && this.new_task.read(cx).value() == title {
                    this.new_task
                        .update(cx, |input, cx| input.set_value("", window, cx));
                }
            },
        );
    }

    fn add_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_project.read(cx).value();
        if name.trim().is_empty() {
            return;
        }
        self.ask(
            "create_project",
            json!({ "name": name }),
            window,
            cx,
            move |this, answer, window, cx| {
                let Some(key) = answer.as_ref().and_then(|answer| answer["key"].as_str()) else {
                    return;
                };
                this.new_project
                    .update(cx, |input, cx| input.set_value("", window, cx));
                if let Some(id) = this
                    .board
                    .projects
                    .iter()
                    .find(|project| project.key == key)
                    .map(|it| it.id.clone())
                {
                    this.choose_project(id, window, cx);
                } else {
                    this.choose_when_loaded(key.to_string(), window, cx);
                }
            },
        );
    }

    /// The answer to a call comes before the board that has its change.
    fn choose_when_loaded(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(client) = &mut self.client else {
            return;
        };
        let answer = client.call("get_board", json!({}));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(board)) = answer.recv().await else {
                return;
            };
            let Ok(board) = serde_json::from_value::<Board>(board) else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let id = board
                    .projects
                    .iter()
                    .find(|project| project.key == key)
                    .map(|project| project.id.clone());
                this.show(board, window, cx);
                if let Some(id) = id {
                    this.choose_project(id, window, cx);
                }
            });
        })
        .detach();
    }

    /// Puts a task before another one of the lane, or at the end.
    pub fn drop_task(
        &mut self,
        id: &str,
        lane_id: &str,
        before: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if before == Some(id) {
            return;
        }
        self.run(
            "move_task",
            json!({ "id": id, "lane_id": lane_id, "before": before }),
            window,
            cx,
        );
    }

    pub fn open_task(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel.as_ref().is_some_and(|panel| panel.task_id == id) {
            return;
        }
        self.close_panel(window, cx);
        if let Some(task) = self.board.task(id).cloned() {
            self.panel = Some(Panel::new(&task, window, cx));
        }
        cx.notify();
    }

    pub fn open_found(&mut self, task: &Task, window: &mut Window, cx: &mut Context<Self>) {
        let id = task.id.clone();
        if self.project_id.as_ref() != Some(&task.project_id) {
            self.set_new_task_lane(None, window, cx);
            self.project_id = Some(task.project_id.clone());
        }
        self.open_task(&id, window, cx);
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_some() {
            self.close_panel(window, cx);
        } else if self.found.is_some() {
            self.clear_search(window, cx);
        } else {
            self.set_new_task_lane(None, window, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self
            .project()
            .map_or("Rattleboard".to_string(), |project| project.name.clone());
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .px_4()
            .h_12()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(title),
            )
            .child(div().flex_1().min_w_4())
            .when(self.project().is_some(), |this| {
                this.child(
                    div()
                        .w_72()
                        .child(Input::new(&self.new_task).id("new-task").small()),
                )
            })
            .child(
                div().w_56().child(
                    Input::new(&self.search)
                        .id("search")
                        .small()
                        .cleanable(true),
                ),
            )
    }
}

impl Render for Desk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.found {
            Some(found) => self.results(found, cx).into_any_element(),
            None => self.lanes(cx).into_any_element(),
        };
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(
                cx.listener(|this, _: &NewTask, window, cx| this.start_new_task(None, window, cx)),
            )
            .on_action(cx.listener(|this, _: &Search, window, cx| {
                this.search
                    .update(cx, |search, cx| search.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &Close, window, cx| this.close(window, cx)))
            .size_full()
            .flex()
            .text_sm()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.header(cx))
                    .when_some(self.problem.clone(), |this, problem| {
                        this.child(
                            div()
                                .id("problem")
                                .flex_none()
                                .px_4()
                                .py_2()
                                .bg(cx.theme().danger.opacity(0.2))
                                .child(problem),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .child(div().flex_1().min_w_0().h_full().child(content))
                            .children(self.panel_view(cx)),
                    ),
            )
    }
}
