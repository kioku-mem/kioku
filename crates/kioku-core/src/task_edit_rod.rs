//! What an edit does to the done-when of a task and to the memory it comes from.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::task::TaskRow;
use crate::task_decision::{self, DecisionChange};
use crate::task_edit::{Changed, EditTask};
use rusqlite::Connection;

/// The changes an edit makes to the done-when and to the memory the task comes from, and the memory it comes from
/// afterwards. A field that already says what is asked for does not change.
///
/// # Errors
/// Returns an error when the task is to be pinned to a memory that does not exist, that the agent does not see or that
/// no longer counts.
pub(crate) fn changes(
    conn: &Connection,
    agent: &AgentInfo,
    row: &TaskRow,
    edit: &EditTask<'_>,
) -> Result<(Vec<Changed>, Option<i64>)> {
    let mut found = Vec::new();
    if let Some(text) = edit
        .done_when
        .filter(|text| Some(*text) != row.done_when.as_deref())
    {
        found.push(Changed {
            field: "done-when",
            before: row.done_when.clone(),
            after: Some(text.to_owned()),
        });
    }
    let mut decision = row.decision;
    match edit.decision {
        DecisionChange::Set(number) if row.decision != Some(number) => {
            task_decision::pin(conn, agent, number)?;
            found.push(Changed {
                field: "decision",
                before: row
                    .decision
                    .map(|old| task_decision::label(conn, agent, old)),
                after: Some(task_decision::label(conn, agent, number)),
            });
            decision = Some(number);
        }
        DecisionChange::Clear if row.decision.is_some() => {
            found.push(Changed {
                field: "decision",
                before: row
                    .decision
                    .map(|old| task_decision::label(conn, agent, old)),
                after: None,
            });
            decision = None;
        }
        _ => {}
    }
    Ok((found, decision))
}
