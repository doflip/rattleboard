//! The `rattleboard serve` process. `cli/src/serve.rt` describes what it says.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use async_channel::{Receiver, Sender};
use serde_json::{Value, json};

/// The version of `serve` that this was written for.
const PROTOCOL: i64 = 1;

/// The `rattleboard` to start: the one in `RATTLEBOARD_BIN`, or else the installed one. An app launcher's
/// PATH may not have `~/.local/bin`.
pub fn program() -> PathBuf {
    if let Some(program) = std::env::var_os("RATTLEBOARD_BIN") {
        return program.into();
    }
    let installed =
        std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/bin/rattleboard"));
    installed
        .filter(|path| path.exists())
        .unwrap_or_else(|| "rattleboard".into())
}

pub type Answer = Result<Value, String>;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Someone changed the board. Without `others`, only this app did.
    Changed { others: bool },
    /// The board can't be read. `Changed` follows when it can again.
    Failed(String),
    /// The server ended, and with it all calls. The last event.
    Closed(String),
}

/// The calls that wait for an answer, or `None` once there will be no more answers.
type Waiting = Arc<Mutex<Option<HashMap<u64, Sender<Answer>>>>>;

pub struct Client {
    stdin: Option<ChildStdin>,
    waiting: Waiting,
    last_id: u64,
    reader: Option<JoinHandle<()>>,
}

impl Client {
    /// Starts the server for the board at `store`, or for the default board.
    pub fn start(program: &Path, store: Option<&Path>) -> io::Result<(Client, Receiver<Event>)> {
        let mut command = Command::new(program);
        if let Some(store) = store {
            command.arg("--store").arg(store);
        }
        let mut child = command
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().expect("stdout is piped");
        let mut stderr = child.stderr.take().expect("stderr is piped");

        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let (events, received) = async_channel::unbounded();
        let answers = waiting.clone();
        let reader = thread::spawn(move || {
            let mut reason = read(BufReader::new(stdout), &answers, &events);
            if reason.is_some() {
                // It doesn't speak our language, so it won't end by itself.
                let _ = child.kill();
            }
            let mut said = String::new();
            let _ = stderr.read_to_string(&mut said);
            let _ = child.wait();
            if !said.trim().is_empty() {
                reason.get_or_insert(said.trim().to_string());
            }
            let reason = reason.unwrap_or_else(|| "The board's server ended.".to_string());
            let left = answers.lock().unwrap().take().unwrap_or_default();
            for call in left.into_values() {
                let _ = call.try_send(Err(reason.clone()));
            }
            let _ = events.try_send(Event::Closed(reason));
        });
        Ok((
            Client {
                stdin,
                waiting,
                last_id: 0,
                reader: Some(reader),
            },
            received,
        ))
    }

    /// Sends a call and returns at once. Its answer comes through the channel.
    pub fn call(&mut self, name: &str, args: Value) -> Receiver<Answer> {
        let (sender, answer) = async_channel::bounded(1);
        self.last_id += 1;
        let id = self.last_id;
        match self.waiting.lock().unwrap().as_mut() {
            Some(waiting) => {
                waiting.insert(id, sender);
            }
            None => {
                let _ = sender.try_send(Err("The board's server isn't running.".to_string()));
                return answer;
            }
        }
        let line = format!("{}\n", json!({ "id": id, "call": name, "args": args }));
        let sent = match &mut self.stdin {
            Some(stdin) => stdin
                .write_all(line.as_bytes())
                .and_then(|()| stdin.flush()),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        };
        if let Err(error) = sent
            && let Some(waiting) = self.waiting.lock().unwrap().as_mut()
            && let Some(call) = waiting.remove(&id)
        {
            let _ = call.try_send(Err(format!("Couldn't reach the board's server: {error}.")));
        }
        answer
    }

    /// Lets the server finish the calls it has, and waits for it to end.
    pub fn finish(&mut self) {
        self.stdin = None;
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl Drop for Client {
    /// Without its stdin the server ends by itself; the reader thread waits for that.
    fn drop(&mut self) {
        self.stdin = None;
    }
}

/// Hands out answers and events until the server ends. Gives a reason if it can't be used.
fn read(stdout: impl BufRead, waiting: &Waiting, events: &Sender<Event>) -> Option<String> {
    for line in stdout.lines() {
        let line = line.ok()?;
        let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
            return Some(format!(
                "This `rattleboard` can't be used by the app. It said: {line}"
            ));
        };
        if let Some(event) = message["event"].as_str() {
            let event = match event {
                "ready" if message["protocol"].as_i64() == Some(PROTOCOL) => continue,
                "ready" => {
                    let version = message["version"].as_str().unwrap_or("unknown");
                    return Some(format!(
                        "The app and `rattleboard` {version} don't fit together. Update both."
                    ));
                }
                "changed" => Event::Changed {
                    others: message["others"].as_bool().unwrap_or(true),
                },
                "failed" => {
                    Event::Failed(message["error"].as_str().unwrap_or_default().to_string())
                }
                _ => continue,
            };
            let _ = events.try_send(event);
            continue;
        }
        let call = message["id"]
            .as_u64()
            .and_then(|id| waiting.lock().unwrap().as_mut()?.remove(&id));
        if let Some(call) = call {
            let answer = match message.get("error") {
                Some(error) => Err(error.as_str().unwrap_or_default().to_string()),
                None => Ok(message["answer"].take()),
            };
            let _ = call.try_send(answer);
        }
    }
    None
}
