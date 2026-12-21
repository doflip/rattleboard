//! The rows, as in the original's `model.rs`.

use serde::{Deserialize, Serialize};

/// The category of a lane. A task's status is always the status of the lane it sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    Backlog,
    Todo,
    Doing,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    /// Files from before format version 3 call this "normal".
    #[serde(rename = "none", alias = "normal")]
    NoPriority,
    Low,
    Medium,
    High,
    Urgent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind {
    #[default]
    Task,
    Bug,
    Feature,
    Improvement,
}

/// Where an agent is with a task. `Working` and `Blocked` hold it: no other agent can claim it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentSession {
    #[default]
    #[serde(rename = "")]
    None,
    Working,
    Blocked,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Auto,
    Light,
    Dark,
}

/// What a sidebar pin points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PinKind {
    Task,
    Cycle,
    Module,
}

/// How a work item links to another work item or an external evidence reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Blocks,
    Relates,
    Evidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub archived: bool,
    pub sort_order: i64,
    pub created_at: i64,
    /// Short uppercase prefix for task ids, like `WEB` in `WEB-12`.
    #[serde(default)]
    pub key: String,
    /// SF Symbol name chosen in the app.
    #[serde(default)]
    pub icon: String,
    /// Color token chosen in the app, like `indigo`.
    #[serde(default)]
    pub color: String,
    /// Up to three `#RRGGBB` colors for the window gradient. Empty uses the project color.
    #[serde(default)]
    pub theme_colors: Vec<String>,
    /// Whether the sidebar follows the system appearance or stays light or dark for this project.
    #[serde(default)]
    pub theme_mode: ThemeMode,
    /// How strongly the theme tints the window, 0 to 100.
    pub theme_intensity: i64,
    /// Grain texture over the theme, 0 (none) to 100.
    #[serde(default)]
    pub theme_grain: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lane {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub status: TaskStatus,
    pub sort_order: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskLabel {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
}

/// A larger piece of work inside a project that groups tasks, like an epic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Module {
    pub id: String,
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub sort_order: i64,
    #[serde(default)]
    pub archived: bool,
}

/// A task, cycle, or module pinned to the top of its project's sidebar page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub id: String,
    pub project_id: String,
    pub kind: PinKind,
    pub item_id: String,
    pub sort_order: i64,
}

/// A link from a work item to another work item (`blocks`, `relates`) or to an evidence URL/path (`evidence`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemLink {
    pub id: String,
    pub source_item: String,
    pub kind: LinkKind,
    #[serde(default)]
    pub target_item: Option<String>,
    #[serde(default)]
    pub target_ref: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskItem {
    pub id: String,
    pub project_id: String,
    /// Empty in files exported before lanes existed; import then picks a lane by status.
    #[serde(default)]
    pub lane_id: String,
    /// Per-project sequence number, shown as `KEY-number`. Never reused.
    #[serde(default)]
    pub number: i64,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub status: TaskStatus,
    pub priority: Priority,
    /// Calendar date as `YYYY-MM-DD`, with no time zone.
    #[serde(default)]
    pub due_date: Option<String>,
    pub sort_order: i64,
    pub created_at: i64,
    #[serde(default)]
    pub completed_at: Option<i64>,
    /// Full resolved Git commit object ID, independent of task completion.
    #[serde(default)]
    pub commit_id: Option<String>,
    /// Read-only Git committer timestamp (ISO 8601 with timezone).
    #[serde(default)]
    pub commit_date: Option<String>,
    #[serde(default)]
    pub label_ids: Vec<String>,
    #[serde(default)]
    pub kind: TaskKind,
    #[serde(default)]
    pub cycle_id: Option<String>,
    #[serde(default)]
    pub module_id: Option<String>,
    /// When the task was archived: hidden from the board, lists, and search, and kept until restored.
    #[serde(default)]
    pub archived_at: Option<i64>,
    /// The agent that holds the task or held it last, like `claude`. Empty when no agent took it.
    #[serde(default)]
    pub agent: String,
    /// What that agent is doing with it. Only `claim_task`, `release_task`, and `set_agent_session`
    /// change these two fields.
    #[serde(default)]
    pub agent_session: AgentSession,
    /// The key of the claim that holds the task: one agent session's, so two sessions with the same
    /// name don't share a claim. `claim_task` makes it and hands it to that session only; empty when
    /// nothing holds the task. Never exported: a claim in a file is stale.
    #[serde(default, skip_serializing)]
    pub agent_claim: String,
}

/// One change to a task, for its history: which field, from what, to what, and when. Values are the
/// text people see (lane and label names, "High", a date), so the history reads the same after the
/// things it names are renamed or deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskChange {
    pub task_id: String,
    pub at: i64,
    /// `created`, `title`, `notes`, `status`, `type`, `priority`, `due date`, `module`, `labels`, `cycle`.
    pub field: String,
    #[serde(default)]
    pub old_value: String,
    #[serde(default)]
    pub new_value: String,
    #[serde(default)]
    pub actor: String,
    /// Empty for an edit made on this device. For one from another device or a connector:
    /// `applied`, `older` (kept, not applied: a newer edit won), `refused` (it broke a rule), or
    /// `renumbered`.
    #[serde(default)]
    pub outcome: String,
    /// This entry's number in this store, for restoring it (`t<seq>`). Export files leave it out.
    #[serde(default)]
    pub seq: i64,
}

/// Everything a project starts with, from the New Project form in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewProject {
    pub name: String,
    /// Empty picks a free key from the name.
    pub key: String,
    /// Empty uses the default icon.
    pub icon: String,
    /// Empty takes the next color in the rotation.
    pub color: String,
    pub theme_colors: Vec<String>,
    pub theme_mode: ThemeMode,
    pub theme_intensity: i64,
    pub theme_grain: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SearchResults {
    pub projects: Vec<Project>,
    pub tasks: Vec<TaskItem>,
    pub modules: Vec<Module>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportMode {
    /// Deletes everything in the store, then loads the file.
    Replace,
    /// Adds items from the file and overwrites items that have the same id.
    Merge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSummary {
    pub projects: u32,
    pub tasks: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCommit {
    pub id: String,
    /// When it was committed, in strict ISO 8601 with its own UTC offset.
    pub timestamp: String,
}

/// A commit to choose from a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentCommit {
    pub commit_id: String,
    pub commit_date: String,
    /// The first line of its message.
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitDetails {
    pub id: String,
    pub repository: String,
    pub text: String,
    pub github_url: Option<String>,
}

impl AgentSession {
    /// The agent holds the task, so no other agent can claim it.
    pub fn holds(self) -> bool {
        matches!(self, Self::Working | Self::Blocked)
    }
}
