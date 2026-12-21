//! Reading what happened to a task, with who and when.

use crate::connection::Store;
use crate::error::Result;
use crate::task;
use std::fmt::Write as _;

/// One thing that happened to a task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskEvent {
    /// When.
    pub at: String,
    /// Who.
    pub agent: String,
    /// What: `opened`, `taken`, `parked`, `noted`, `closed`, `reopened`, `moved`, `edited`, `handed`, `stuck`,
    /// `unstuck`, `child_out`, `child_in`, `after_added`, `after_dropped` or `relocated`.
    pub action: String,
    /// What it carried: a note, a result with its reason and proof, a reason, or where a task went.
    pub detail: String,
}

/// Everything that happened to a task, oldest first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskHistory {
    /// The id.
    pub id: String,
    /// The title.
    pub title: String,
    /// What happened.
    pub events: Vec<TaskEvent>,
}

fn event_detail(
    action: &str,
    detail: Option<String>,
    note: Option<String>,
    step: (Option<String>, Option<String>, Option<String>),
) -> String {
    let (result, reason, proof) = step;
    match action {
        "parked" | "noted" => note.unwrap_or_default(),
        "closed" => {
            let mut text = result.unwrap_or_default();
            if let Some(reason) = reason {
                write!(text, " | reason: {reason}").ok();
            }
            if let Some(proof) = proof {
                write!(text, " | proof: {proof}").ok();
            }
            text
        }
        "taken" => reason.unwrap_or_default(),
        "reopened" => format!("reason: {}", reason.unwrap_or_default()),
        "opened" | "edited" | "handed" | "stuck" | "child_out" | "child_in" | "after_added"
        | "after_dropped" | "relocated" => detail.unwrap_or_default(),
        "moved" => {
            let mut text = detail.unwrap_or_default();
            if let Some(reason) = reason {
                write!(text, " | reason: {reason}").ok();
            }
            text
        }
        _ => String::new(),
    }
}

impl Store {
    /// Reads everything that happened to a task, with who and when.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the task does not exist.
    pub fn task_history(&self, caller: &str, token: &str) -> Result<TaskHistory> {
        let agent = self.agent(caller)?;
        let row = task::find(&self.conn, &agent, token)?;
        let mut statement = self.conn.prepare(
            "SELECT e.at, e.agent, e.action, e.detail, n.text, s.result, s.reason, s.proof \
             FROM event AS e LEFT JOIN task_note AS n ON n.id = e.note LEFT JOIN task_step AS s ON s.id = e.step \
             WHERE e.task = ?1 ORDER BY e.at, e.id",
        )?;
        let events = statement
            .query_map([&row.id], |found| {
                let action: String = found.get(2)?;
                let detail = event_detail(
                    &action,
                    found.get(3)?,
                    found.get(4)?,
                    (found.get(5)?, found.get(6)?, found.get(7)?),
                );
                Ok(TaskEvent {
                    at: found.get(0)?,
                    agent: found.get(1)?,
                    action,
                    detail,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(TaskHistory {
            id: row.id,
            title: row.title,
            events,
        })
    }
}
