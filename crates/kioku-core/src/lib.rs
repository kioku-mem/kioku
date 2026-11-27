//! Core library of Kioku: a memory for assistants, kept in one SQLite file per house.

pub mod agent;
mod chain;
pub mod connection;
pub mod context;
mod create;
mod doctor;
pub mod drawer;
pub mod error;
pub mod fscheck;
mod guard;
pub mod home;
pub mod memory;
pub mod migrate;
pub mod names;
pub mod origin;
mod origin_search;
pub mod render;
pub mod search;
pub mod supersede;
pub mod tokenizer;

pub use agent::{AgentInfo, AgentKind};
pub use connection::{Options, Store};
pub use drawer::DrawerInfo;
pub use error::{Class, Error, Result};
pub use memory::{DrawerChoice, Kind, MemoryView, NewMemory, Saved};
pub use search::{Found, Hit, Scope, Search, Searched};
pub use supersede::{Adopted, Replaced, Replacement};
pub use tokenizer::Tokenizer;

/// Returns the version of the package.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
