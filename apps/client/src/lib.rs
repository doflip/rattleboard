//! The board as an app sees it: `rattleboard serve` in the background, and the rows it answers with.
//! All rules and data stay in the Rattle core.

mod board;
mod server;

pub use async_channel::Receiver;
pub use board::{Board, Label, Lane, Module, Project, Task};
pub use server::{Answer, Client, Event, program};
