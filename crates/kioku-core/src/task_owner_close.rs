//! Closing a task of the owner: the proof is a decision of the task saved by whoever closes it, which is what
//! `--ok` writes. The owner abandons a task of his own without one.

use crate::agent::{AgentInfo, AgentKind};
use crate::error::{Error, Result};
use crate::task::TaskRow;
use crate::task_close::CloseTask;
use crate::task_owner;
use rusqlite::Connection;

/// Whether `proof` is a memory that is a decision of the task, saved by `agent`.
fn is_own_decision(
    conn: &Connection,
    row: &TaskRow,
    agent: &str,
    proof: Option<&str>,
) -> Result<bool> {
    let Some(digits) = proof.and_then(|text| text.strip_prefix("memory #")) else {
        return Ok(false);
    };
    let Ok(number) = digits.parse::<i64>() else {
        return Ok(false);
    };
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM memory WHERE id = ?1 AND kind = 'decision' AND task = ?2 AND owner = ?3)",
        (number, &row.id, agent),
        |found| found.get(0),
    )?)
}

/// Checks what closing `row` asks for before anything is written. `proof` is the proof as it was read.
///
/// # Errors
/// Returns a usage error when `--ok` and `--proof` come together or `--ok` is on a task that does not wait for the
/// owner, when a task of the owner is closed as done with a proof that is not a decision of the task saved by the one
/// who closes, and a refusal when another agent abandons it without the phrase.
pub(crate) fn gate(
    conn: &Connection,
    info: &AgentInfo,
    row: &TaskRow,
    close: &CloseTask<'_>,
    proof: Option<&str>,
) -> Result<()> {
    if close.ok.is_some() && close.proof.is_some() {
        return Err(Error::Usage(
            "--ok and --proof do not go together: --ok keeps the phrase as the proof of the closing".to_owned(),
        ));
    }
    task_owner::check_applies(row, close.ok)?;
    if !row.for_owner || close.ok.is_some() || is_own_decision(conn, row, &info.name, proof)? {
        return Ok(());
    }
    if close.result == "done" {
        return Err(Error::Usage(format!(
            "task {} is an owner task: it is closed as done with the phrase of whoever closes it, `kioku close {} --done --reason <why> --ok \"<what the owner said>\"`, or with a proof that is a decision of this task that you saved",
            row.id, row.id
        )));
    }
    if info.kind == AgentKind::Owner {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "task {id} is held by {owner}, and an owner task is abandoned only with the phrase of the owner, `kioku close {id} --abandoned --reason <why> --ok \"<what the owner said>\"`; or leave a note with `kioku note {id} \"<note>\"`",
        id = row.id,
        owner = crate::render::escape_line(row.holder.as_deref().unwrap_or("the owner"))
    )))
}
