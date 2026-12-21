use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rattleboard_client::{Client, Event, Receiver};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::CoreError;
use crate::model::*;

type Answer<T> = Result<T, CoreError>;

/// The board, through a `rattleboard serve` of its own.
pub struct ProjectStore {
    path: String,
    line: Mutex<Line>,
}

#[derive(Default)]
struct Line {
    /// `None` before the first call and after the server ended; the next call starts one.
    server: Option<(Client, Receiver<Event>)>,
    version: i64,
    /// The last answer to each question. It stands in while the board can't be read, since the app
    /// would show an empty board then.
    remembered: HashMap<String, Value>,
}

impl Line {
    fn start(&mut self, path: &str) -> Answer<&mut Client> {
        if self.server.is_none() {
            let program = rattleboard_client::program();
            // Only the default board is made when there is none.
            let store = (path != crate::cli::default_store()).then(|| Path::new(path));
            let server = Client::start(&program, store).map_err(|error| {
                CoreError(format!("Couldn't start {}: {error}.", program.display()))
            })?;
            self.server = Some(server);
        }
        Ok(&mut self.server.as_mut().unwrap().0)
    }

    /// Takes in what the server said on its own.
    fn listen(&mut self) {
        while let Some(event) = self
            .server
            .as_ref()
            .and_then(|(_, events)| events.try_recv().ok())
        {
            match event {
                Event::Changed { others } => self.version += i64::from(others),
                Event::Failed(_) => {}
                Event::Closed(_) => {
                    self.server = None;
                    // Others may have changed the board until there is a new one.
                    self.version += 1;
                }
            }
        }
    }

    fn call(&mut self, path: &str, name: &str, args: &Value) -> Answer<Value> {
        self.listen();
        let answer = self.start(path)?.call(&serve_name(name), args.clone());
        answer
            .recv_blocking()
            .unwrap_or_else(|_| Err("The board's server ended.".to_string()))
            .map_err(CoreError)
    }
}

/// `serve` has the functions of OpenBoard's store under `store.`, and its own without it.
fn serve_name(name: &str) -> String {
    match name {
        "recent_commits" => name.to_string(),
        _ => format!("store.{name}"),
    }
}

impl ProjectStore {
    pub fn open(path: String) -> Answer<Arc<Self>> {
        let store = Self {
            path,
            line: Mutex::default(),
        };
        store.projects(true)?;
        Ok(Arc::new(store))
    }

    fn line(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn call<T: DeserializeOwned>(&self, name: &str, args: Value) -> Answer<T> {
        let answer = self.line().call(&self.path, name, &args)?;
        read(name, &answer)
    }

    /// A question whose last answer is better than none.
    fn look<T: DeserializeOwned>(&self, name: &str, args: Value) -> Answer<T> {
        let mut line = self.line();
        let key = format!("{name} {args}");
        match line.call(&self.path, name, &args) {
            Ok(answer) => {
                let read = read(name, &answer);
                line.remembered.insert(key, answer);
                read
            }
            Err(error) => match line.remembered.get(&key) {
                Some(answer) => read(name, answer),
                None => Err(error),
            },
        }
    }

    /// Moves when others changed the board, not for what this app does.
    pub fn data_version(&self) -> Answer<i64> {
        let mut line = self.line();
        line.listen();
        Ok(line.version)
    }

    // Projects

    pub fn projects(&self, include_archived: bool) -> Answer<Vec<Project>> {
        self.look("projects", json!({ "include_archived": include_archived }))
    }

    pub fn create_project_from(&self, draft: NewProject) -> Answer<Project> {
        self.call("create_project_from", row(&draft))
    }

    pub fn update_project(&self, project: Project) -> Answer<Project> {
        self.call("update_project", json!({ "project": project }))
    }

    pub fn move_project(&self, id: String, index: u32) -> Answer<Vec<Project>> {
        self.call("move_project", json!({ "id": id, "index": index }))
    }

    pub fn set_project_archived(&self, id: String, archived: bool) -> Answer<Project> {
        self.call(
            "set_project_archived",
            json!({ "id": id, "archived": archived }),
        )
    }

    pub fn delete_project(&self, id: String) -> Answer<()> {
        self.call("delete_project", json!({ "id": id }))
    }

    pub fn project_repository(&self, project_id: String) -> Answer<Option<String>> {
        self.look("project_repository", json!({ "project_id": project_id }))
    }

    pub fn set_project_repository(&self, project_id: String, path: Option<String>) -> Answer<()> {
        self.call(
            "set_project_repository",
            json!({ "project_id": project_id, "path": path }),
        )
    }

    pub fn commit_details(&self, project_id: String, id: String) -> Answer<CommitDetails> {
        self.call(
            "commit_details",
            json!({ "project_id": project_id, "id": id }),
        )
    }

    pub fn resolve_commit(&self, project_id: String, id: String) -> Answer<GitCommit> {
        self.call(
            "resolve_commit",
            json!({ "project_id": project_id, "id": id }),
        )
    }

    /// Saves the Project Settings form in one go; when any part is refused, nothing is saved.
    pub fn save_project_settings(
        &self,
        project: Project,
        labels: Vec<TaskLabel>,
        new_label_name: String,
        new_label_color: String,
        repository: Option<String>,
    ) -> Answer<Project> {
        self.call(
            "save_project_settings",
            json!({
                "project": project,
                "labels": labels,
                "new_label_name": new_label_name,
                "new_label_color": new_label_color,
                "repository": repository,
            }),
        )
    }

    /// The newest 50 commits of the project's repository. OpenBoard doesn't have this one.
    pub fn recent_commits(&self, project_id: String) -> Answer<Vec<RecentCommit>> {
        self.call("recent_commits", json!({ "project": project_id }))
    }

    // Lanes

    pub fn lanes(&self, project_id: String) -> Answer<Vec<Lane>> {
        self.look("lanes", json!({ "project_id": project_id }))
    }

    pub fn create_lane(
        &self,
        project_id: String,
        name: String,
        status: TaskStatus,
    ) -> Answer<Lane> {
        self.call(
            "create_lane",
            json!({ "project_id": project_id, "name": name, "status": status }),
        )
    }

    pub fn rename_lane(&self, id: String, name: String) -> Answer<Lane> {
        self.call("rename_lane", json!({ "id": id, "name": name }))
    }

    pub fn set_lane_status(&self, id: String, status: TaskStatus) -> Answer<Lane> {
        self.call("set_lane_status", json!({ "id": id, "status": status }))
    }

    pub fn move_lane(&self, id: String, index: u32) -> Answer<Vec<Lane>> {
        self.call("move_lane", json!({ "id": id, "index": index }))
    }

    pub fn delete_lane(&self, id: String, move_tasks_to: String) -> Answer<()> {
        self.call(
            "delete_lane",
            json!({ "id": id, "move_tasks_to": move_tasks_to }),
        )
    }

    // Labels and modules

    pub fn labels(&self, project_id: String) -> Answer<Vec<TaskLabel>> {
        self.look("labels", json!({ "project_id": project_id }))
    }

    pub fn create_label(
        &self,
        project_id: String,
        name: String,
        color: String,
    ) -> Answer<TaskLabel> {
        self.call(
            "create_label",
            json!({ "project_id": project_id, "name": name, "color": color }),
        )
    }

    pub fn update_label(&self, label: TaskLabel) -> Answer<TaskLabel> {
        self.call("update_label", json!({ "label": label }))
    }

    pub fn delete_label(&self, id: String) -> Answer<()> {
        self.call("delete_label", json!({ "id": id }))
    }

    pub fn modules(&self, project_id: String) -> Answer<Vec<Module>> {
        self.look("modules", json!({ "project_id": project_id }))
    }

    pub fn create_module(
        &self,
        project_id: String,
        name: String,
        description: String,
    ) -> Answer<Module> {
        self.call(
            "create_module",
            json!({ "project_id": project_id, "name": name, "description": description }),
        )
    }

    pub fn update_module(&self, module: Module) -> Answer<Module> {
        self.call("update_module", json!({ "module": module }))
    }

    pub fn delete_module(&self, id: String) -> Answer<()> {
        self.call("delete_module", json!({ "id": id }))
    }

    // Tasks

    pub fn tasks(&self, project_id: String) -> Answer<Vec<TaskItem>> {
        self.look("tasks", json!({ "project_id": project_id }))
    }

    pub fn archived_tasks(&self, project_id: String) -> Answer<Vec<TaskItem>> {
        self.look("archived_tasks", json!({ "project_id": project_id }))
    }

    pub fn task(&self, id: String) -> Answer<Option<TaskItem>> {
        self.look("task", json!({ "id": id }))
    }

    pub fn create_task(&self, lane_id: String, title: String, at_top: bool) -> Answer<TaskItem> {
        self.call(
            "create_task",
            json!({ "lane_id": lane_id, "title": title, "at_top": at_top }),
        )
    }

    pub fn update_task(&self, task: TaskItem) -> Answer<TaskItem> {
        self.call("update_task", json!({ "task": task }))
    }

    pub fn update_task_from(&self, base: TaskItem, edited: TaskItem) -> Answer<TaskItem> {
        self.call(
            "update_task_from",
            json!({ "base": base, "edited": edited }),
        )
    }

    pub fn set_task_labels(&self, task_id: String, label_ids: Vec<String>) -> Answer<TaskItem> {
        self.call(
            "set_task_labels",
            json!({ "task_id": task_id, "label_ids": label_ids }),
        )
    }

    pub fn move_task(&self, id: String, lane_id: String, index: u32) -> Answer<TaskItem> {
        self.call(
            "move_task",
            json!({ "id": id, "lane_id": lane_id, "index": index }),
        )
    }

    pub fn set_task_status(&self, id: String, status: TaskStatus) -> Answer<TaskItem> {
        self.call("set_task_status", json!({ "id": id, "status": status }))
    }

    pub fn archive_task(&self, id: String) -> Answer<TaskItem> {
        self.call("archive_task", json!({ "id": id }))
    }

    pub fn restore_task(&self, id: String) -> Answer<TaskItem> {
        self.call("restore_task", json!({ "id": id }))
    }

    pub fn delete_task(&self, id: String) -> Answer<()> {
        self.call("delete_task", json!({ "id": id }))
    }

    pub fn release_task(
        &self,
        id: String,
        agent: Option<String>,
        claim: Option<String>,
    ) -> Answer<TaskItem> {
        self.call(
            "release_task",
            json!({ "id": id, "agent": agent, "claim": claim }),
        )
    }

    pub fn task_history(&self, task_id: String) -> Answer<Vec<TaskChange>> {
        self.look("task_history", json!({ "task_id": task_id }))
    }

    pub fn restore_change(&self, change: String) -> Answer<()> {
        self.call("restore_change", json!({ "change": change }))
    }

    pub fn search(&self, query: String, limit: u32) -> Answer<SearchResults> {
        self.call("search", json!({ "query": query, "limit": limit }))
    }

    // Pins and links

    pub fn pins(&self, project_id: String) -> Answer<Vec<Pin>> {
        self.look("pins", json!({ "project_id": project_id }))
    }

    pub fn pin_item(&self, kind: PinKind, item_id: String) -> Answer<Pin> {
        self.call("pin_item", json!({ "kind": kind, "item_id": item_id }))
    }

    pub fn unpin_item(&self, kind: PinKind, item_id: String) -> Answer<()> {
        self.call("unpin_item", json!({ "kind": kind, "item_id": item_id }))
    }

    pub fn move_pin(&self, id: String, index: u32) -> Answer<Vec<Pin>> {
        self.call("move_pin", json!({ "id": id, "index": index }))
    }

    pub fn item_links(&self, task_id: Option<String>) -> Answer<Vec<ItemLink>> {
        self.look("item_links", json!({ "task_id": task_id }))
    }

    pub fn create_item_link(
        &self,
        source_item: String,
        kind: LinkKind,
        target_item: Option<String>,
        target_ref: Option<String>,
    ) -> Answer<ItemLink> {
        let args = json!({
            "source_item": source_item, "kind": kind, "target_item": target_item, "target_ref": target_ref,
        });
        self.call("create_item_link", args)
    }

    pub fn delete_item_link(&self, id: String) -> Answer<()> {
        self.call("delete_item_link", json!({ "id": id }))
    }

    pub fn blocked_task_ids(&self, project_id: Option<String>) -> Answer<Vec<String>> {
        self.look("blocked_task_ids", json!({ "project_id": project_id }))
    }

    // Files

    pub fn export_json(&self) -> Answer<String> {
        self.call("export_json", json!({}))
    }

    pub fn export_project_json(&self, project_id: String) -> Answer<String> {
        self.call("export_project_json", json!({ "project_id": project_id }))
    }

    pub fn import_json(&self, json: String, mode: ImportMode) -> Answer<ImportSummary> {
        self.call("import_json", json!({ "json": json, "mode": mode }))
    }
}

fn row(row: &impl Serialize) -> Value {
    serde_json::to_value(row).expect("rows are plain data")
}

fn read<T: DeserializeOwned>(name: &str, answer: &Value) -> Answer<T> {
    T::deserialize(answer).map_err(|error| {
        CoreError(format!(
            "`rattleboard` answered {name} in another form: {error}."
        ))
    })
}
