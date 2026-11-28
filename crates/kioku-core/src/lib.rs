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
mod health;
pub mod home;
pub mod hops;
mod jot;
pub mod link;
pub mod memory;
pub mod migrate;
pub mod names;
pub mod origin;
mod origin_search;
pub mod relations;
pub mod render;
mod render_jots;
mod render_search;
pub mod search;
mod search_jots;
mod search_personal;
pub mod supersede;
pub mod task_words;
pub mod tokenizer;

pub use agent::{AgentInfo, AgentKind};
pub use connection::{Options, Store};
pub use drawer::DrawerInfo;
pub use error::{Class, Error, Result};
pub use health::{Fault, Health, Verdict};
pub use jot::{Jotted, NewJot};
pub use link::Linked;
pub use memory::{DrawerChoice, Kind, MemoryView, NewMemory, Saved};
pub use relations::{History, Step};
pub use search::{Found, Hit, Scope, Search, Searched};
pub use search_jots::JotHit;
pub use supersede::{Adopted, Replaced, Replacement};
pub use tokenizer::Tokenizer;

/// Returns the version of the package.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
