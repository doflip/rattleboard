//! Stands in for OpenBoard's `openboard-core`, so that its Linux app runs on the Rattle core. The
//! names and types are the original's; each function of `ProjectStore` is the call `store.<function>`
//! of `rattleboard serve`, which `core/src/rows.rt` answers.

pub mod cli;
mod model;
mod store;

pub use model::{
    AgentSession, CommitDetails, GitCommit, ImportMode, ImportSummary, ItemLink, Lane, LinkKind,
    Module, NewProject, Pin, PinKind, Priority, Project, RecentCommit, SearchResults, TaskChange,
    TaskItem, TaskKind, TaskLabel, TaskStatus, ThemeMode,
};
pub use store::ProjectStore;

/// Why a call failed, in words for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreError(pub(crate) String);

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CoreError {}
