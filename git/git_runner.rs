//! Runs `git` for `core/src/git.rt`, which decides what to ask and what the answers mean.

use std::process::Command;

pub struct Answer {
    status: u8,
    text: String,
}

/// Runs `git` in the folder `path` and waits for it. The arguments are separated by NUL.
pub fn run(path: &str, args: &str) -> Answer {
    let mut command = Command::new("git");
    // Look only in that folder, never in a repository that the launching shell names.
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    let output = command
        .args(["--no-pager", "--no-replace-objects", "-c", "log.showSignature=false", "-C", path])
        .args(args.split('\0'))
        .env("GIT_TERMINAL_PROMPT", "0")
        .output();
    let (status, text) = match output {
        Err(_) => (NOT_STARTED, String::new()),
        Ok(output) if !output.status.success() => (REFUSED, String::new()),
        Ok(output) => match String::from_utf8(output.stdout) {
            Ok(text) => (DONE, text.trim().to_owned()),
            Err(_) => (NOT_TEXT, String::new()),
        },
    };
    Answer { status, text }
}

// `core/src/git.rt` has these numbers too.
const DONE: u8 = 0;
const REFUSED: u8 = 1;
const NOT_STARTED: u8 = 2;
const NOT_TEXT: u8 = 3;

pub fn status(answer: &Answer) -> u8 {
    answer.status
}

/// What it printed, without the space around it. Empty unless the status is `DONE`.
pub fn text(answer: &Answer) -> &str {
    &answer.text
}
