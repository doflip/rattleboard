//! The rows of `get_board`. Fields that no screen uses are left out.

use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Board {
    pub projects: Vec<Project>,
    pub lanes: Vec<Lane>,
    pub labels: Vec<Label>,
    pub modules: Vec<Module>,
    pub tasks: Vec<Task>,
    /// The path of each linked repository, by project id.
    pub repositories: BTreeMap<String, String>,
    /// Ids of the open tasks that wait for another one.
    pub blocked: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Project {
    pub id: String,
    pub key: String,
    pub name: String,
    pub color: String,
    pub archived: bool,
    pub sort_order: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Lane {
    pub id: String,
    pub project_id: String,
    pub name: String,
    /// `backlog`, `todo`, `doing` or `done`.
    pub status: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Label {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Module {
    pub id: String,
    pub project_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub lane_id: String,
    pub number: i64,
    pub title: String,
    pub notes: String,
    pub status: String,
    pub priority: String,
    pub kind: String,
    pub due_date: Option<String>,
    pub sort_order: i64,
    pub label_ids: Vec<String>,
    pub module_id: Option<String>,
    pub archived_at: Option<i64>,
    pub commit_id: Option<String>,
    /// Who holds the task, or held it last.
    pub agent: String,
    /// `idle`, `working` or `blocked`; anything but `idle` means that the agent holds it. The core
    /// leaves it empty for a task that nobody ever claimed.
    pub agent_session: String,
}

impl Task {
    pub fn is_held(&self) -> bool {
        self.agent_session == "working" || self.agent_session == "blocked"
    }
}

impl Board {
    /// The projects that aren't archived, as the sidebar lists them.
    pub fn active_projects(&self) -> Vec<&Project> {
        let mut projects: Vec<_> = self
            .projects
            .iter()
            .filter(|project| !project.archived)
            .collect();
        projects.sort_by_key(|project| (project.sort_order, project.created_at, &project.id));
        projects
    }

    pub fn project(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|project| project.id == id)
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    /// `WEB-12`, which is how the tools name a task.
    pub fn name_of(&self, task: &Task) -> String {
        let key = self
            .project(&task.project_id)
            .map_or("", |project| project.key.as_str());
        format!("{key}-{}", task.number)
    }

    pub fn task_named(&self, name: &str) -> Option<&Task> {
        let (key, number) = name.rsplit_once('-')?;
        let number: i64 = number.parse().ok()?;
        let project = self.projects.iter().find(|project| project.key == key)?;
        self.tasks
            .iter()
            .find(|task| task.project_id == project.id && task.number == number)
    }

    pub fn lanes_of(&self, project_id: &str) -> Vec<&Lane> {
        let mut lanes: Vec<_> = self
            .lanes
            .iter()
            .filter(|lane| lane.project_id == project_id)
            .collect();
        lanes.sort_by_key(|lane| (lane.sort_order, &lane.id));
        lanes
    }

    pub fn labels_of(&self, project_id: &str) -> Vec<&Label> {
        let mut labels: Vec<_> = self
            .labels
            .iter()
            .filter(|label| label.project_id == project_id)
            .collect();
        labels.sort_by_key(|label| (label.sort_order, &label.name));
        labels
    }

    /// The lane's tasks in order, without the archived ones.
    pub fn tasks_in(&self, lane_id: &str) -> Vec<&Task> {
        let mut tasks: Vec<_> = self
            .tasks
            .iter()
            .filter(|task| task.lane_id == lane_id && task.archived_at.is_none())
            .collect();
        tasks.sort_by_key(|task| (task.sort_order, &task.id));
        tasks
    }

    pub fn open_count(&self, project_id: &str) -> usize {
        let is_open = |task: &&Task| {
            task.project_id == project_id && task.archived_at.is_none() && task.status != "done"
        };
        self.tasks.iter().filter(is_open).count()
    }
}
