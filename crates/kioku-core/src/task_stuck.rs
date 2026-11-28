//! Marking a task stuck with what it lacks to go on, and taking the mark away. The mark is not a state: the task
//! stays as it was and so does the agent that holds it.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::task;
use crate::task_owner;

/// What a marking did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Marked {
    /// The id of the task.
    pub id: String,
    /// What the task lacks now; `None` when the mark was taken away.
    pub missing: Option<String>,
    /// The number of the decision that keeps the phrase of the owner, when one was given.
    pub phrase: Option<i64>,
}

impl Store {
    /// Marks a task stuck with what it lacks, or takes the mark away when `missing` is `None`, for `caller`. The
    /// one who may edit the task may mark it: a task that nobody holds, any agent that may write in its drawer; one
    /// that an agent holds, only that agent; a closed one never.
    ///
    /// # Errors
    /// Returns an error when the text is not allowed, the task does not exist, is closed, is held by another agent
    /// or is in a drawer the caller may not write in, or when the task already has that mark or has none to clear.
    pub fn mark_task(
        &mut self,
        caller: &str,
        token: &str,
        missing: Option<&str>,
        ok: Option<&str>,
    ) -> Result<Marked> {
        if let Some(text) = missing {
            crate::task_rod::check_missing(text)?;
        }
        let (tx, info) = task::begin(self, caller, "mark")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        if row.state == "closed" {
            return Err(task::closed(&row));
        }
        let what = if missing.is_some() {
            "marking it stuck"
        } else {
            "clearing its stuck mark"
        };
        task_owner::check_phrase_given(&info, &row, ok, what)?;
        if let Some(holder) = row
            .holder
            .as_deref()
            .filter(|holder| *holder != caller && !row.for_owner)
        {
            return Err(task::held_by(&row.id, holder));
        }
        match (missing, row.stuck.as_deref()) {
            (None, None) => {
                return Err(Error::Refused(format!(
                    "task {} is not stuck, so there is no mark to clear; see it with `kioku show {}`",
                    row.id, row.id
                )));
            }
            (Some(text), Some(mark)) if text == mark => {
                return Err(Error::Refused(format!(
                    "task {} is already stuck with that: nothing was changed; see it with `kioku show {}`",
                    row.id, row.id
                )));
            }
            _ => {}
        }
        let phrase = task_owner::keep_given(&tx, caller, &row, ok)?;
        tx.execute(
            "INSERT INTO task_stuck (task, agent, missing) VALUES (?1, ?2, ?3)",
            (&row.id, caller, missing),
        )?;
        task_owner::seal(&tx, phrase)?;
        tx.commit()?;
        Ok(Marked {
            id: row.id,
            missing: missing.map(str::to_owned),
            phrase,
        })
    }
}
