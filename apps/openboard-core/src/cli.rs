//! What the app takes from the original's command line.

use std::path::PathBuf;
use std::process::Command;

/// Where `rattleboard` keeps its board (`default_store` in `cli/src/main.rt`).
pub fn default_store() -> String {
    let folder = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    folder
        .join("Rattleboard/Rattleboard.jsonl")
        .to_string_lossy()
        .into_owned()
}

/// Runs the `rattleboard` command instead of the app.
pub fn run(arguments: Vec<String>) -> i32 {
    let program = rattleboard_client::program();
    match Command::new(&program).args(arguments).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!(
                "rattleboard: Couldn't start {}: {error}.",
                program.display()
            );
            1
        }
    }
}
