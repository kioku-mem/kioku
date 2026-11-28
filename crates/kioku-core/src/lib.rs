//! Core library of Kioku: a memory for assistants, kept in one SQLite file per house.

pub mod agent;
mod chain;
pub mod connection;
pub mod context;
mod create;
mod doctor;
pub mod drawer;
mod drawer_describe;
mod drawer_folder;
mod drawer_name;
mod drawer_work;
pub mod error;
pub mod fscheck;
mod guard;
mod health;
pub mod home;
pub mod hops;
pub mod idle;
mod jot;
mod kind;
pub mod link;
pub mod memory;
pub mod migrate;
pub mod names;
pub mod origin;
mod origin_search;
pub mod pin;
pub mod relations;
pub mod render;
pub mod render_drawers;
mod render_idle;
mod render_jots;
mod render_search;
pub mod render_task;
mod render_task_edit;
mod render_task_list;
mod render_task_show;
pub mod search;
mod search_jots;
mod search_personal;
mod search_tasks;
mod search_terms;
pub mod supersede;
mod task;
mod task_close;
mod task_contents;
mod task_cycle;
mod task_door;
mod task_edit;
mod task_hand;
mod task_idea;
mod task_line;
mod task_list;
mod task_memory;
mod task_open;
mod task_proof;
mod task_show;
pub mod task_words;
pub mod tokenizer;

pub use agent::{AgentInfo, AgentKind};
pub use connection::{Options, Store};
pub use drawer::DrawerInfo;
pub use drawer_describe::{Described, Description, MAX_LINE_LETTERS, MAX_LINES};
pub use drawer_folder::FolderInfo;
pub use drawer_name::Named;
pub use drawer_work::{DrawerWork, TASKS_PER_DRAWER};
pub use error::{Class, Error, Result};
pub use health::{Fault, Health, Verdict};
pub use idle::{IdleTask, IdleTasks, Idled};
pub use jot::{Jotted, NewJot};
pub use link::Linked;
pub use memory::{DrawerChoice, Kind, MemoryView, NewMemory, Saved};
pub use pin::Pinned;
pub use relations::{History, Step};
pub use search::{Found, Hit, Scope, Search, Searched};
pub use search_jots::JotHit;
pub use supersede::{Adopted, Replaced, Replacement};
pub use task_close::{Children, CloseTask, Closed};
pub use task_contents::{TakeContents, TaskContents};
pub use task_cycle::Taken;
pub use task_edit::{Changed, EditTask, Edited, NameChange};
pub use task_hand::Handed;
pub use task_idea::NewIdea;
pub use task_line::TaskLine;
pub use task_list::{DEFAULT_LIST_LIMIT, ListTasks, Listed, Looking};
pub use task_open::{NewTask, Opened};
pub use task_show::{ChildView, NoteView, TaskEvent, TaskHistory, TaskView};
pub use tokenizer::Tokenizer;

/// Returns the version of the package.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
