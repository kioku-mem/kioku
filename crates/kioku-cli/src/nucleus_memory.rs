//! An agreement of a session, written also as a memory of the task the session holds.

use crate::session::declared_agent;
use kioku_core::render::escape_line;
use kioku_core::{AgentKind, Agreement, Error, Store};
use std::path::Path;

/// How many letters of the session go in the title of the memory.
const SESSION_LETTERS: usize = 8;
/// How the title of the memory of an agreement starts.
pub(crate) const AGREEMENT_TITLE: &str = "Session agreement: ";

/// The title of the memory of the agreement `key` of a session.
pub(crate) fn title(session: &str, key: &str) -> String {
    let short: String = session.chars().take(SESSION_LETTERS).collect();
    format!("{AGREEMENT_TITLE}{key} ({short})")
}

fn unreached(error: &Error) -> String {
    format!(
        "this agreement did not reach the memory: {}",
        escape_line(&error.to_string())
    )
}

fn memory_line(task: &str, agreement: Agreement) -> String {
    let task = escape_line(task);
    match agreement {
        Agreement::Saved(id) => format!("memory #{id} | task {task}"),
        Agreement::Replaced { new, old } => {
            format!("memory #{new} | task {task} | supersedes #{old}")
        }
        Agreement::Unchanged(id) => format!("memory #{id} | task {task} | unchanged"),
    }
}

/// The line that follows an agreement: where it went as a memory, or why it did not. `None` when the caller has no
/// agent or may not write memories. The agreement is already in the notes, whatever this says.
pub(crate) fn line_after(
    home: &Path,
    session: &str,
    rung: Option<&str>,
    key: &str,
    text: &str,
) -> Option<String> {
    let agent = declared_agent().ok().flatten()?;
    let mut store = match Store::open(home) {
        Ok(store) => store,
        Err(error) => return Some(rung.map_or_else(dies_with_session, |_| unreached(&error))),
    };
    match store.agent(&agent) {
        Ok(info) if info.kind == AgentKind::Worker => return None,
        Ok(_) => {}
        Err(error) => return Some(rung.map_or_else(dies_with_session, |_| unreached(&error))),
    }
    let Some(task) = rung else {
        return Some(dies_with_session());
    };
    Some(
        match store.note_agreement(&agent, task, &title(session, key), text) {
            Ok(agreement) => memory_line(task, agreement),
            Err(error) => unreached(&error),
        },
    )
}

fn dies_with_session() -> String {
    "no task taken: this agreement dies with the session".to_owned()
}
