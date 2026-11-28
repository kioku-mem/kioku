//! Closing a task as done stops once, without writing anything, when what it keeps names a live step of its own work
//! that is older than it; the answers (`--also`, `--keep`, `--keep-all`) let it close, and `--also` closes the step
//! together with the task.

use crate::agent::AgentInfo;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, Step, TaskRow};
use crate::task_close::CloseTask;
use rusqlite::Connection;
use std::fmt::Write as _;
use std::path::Path;

/// The most steps the stop names; the others are counted.
const MOST_LINES: usize = 3;

/// A live task of the work that is not the task being closed, nor above it, nor below it.
struct Candidate {
    id: String,
    born: i64,
    state: String,
    title: String,
    holder: Option<String>,
}

/// What the closing goes on with once it is answered: the steps that close together with the task.
#[derive(Default)]
pub(crate) struct Plan {
    also: Vec<TaskRow>,
}

/// Whether `text` holds `id` as a whole word: no letter, digit or hyphen right before it and no letter or digit right
/// after it. It reads ids and no language.
fn names(text: &str, id: &str) -> bool {
    let mut from = 0_usize;
    while let Some(found) = text.get(from..).and_then(|rest| rest.find(id)) {
        let start = from.saturating_add(found);
        let end = start.saturating_add(id.len());
        let before = text.get(..start).and_then(|head| head.chars().next_back());
        let after = text.get(end..).and_then(|tail| tail.chars().next());
        let glued_before = before.is_some_and(|c| c.is_alphanumeric() || c == '-');
        if !glued_before && !after.is_some_and(char::is_alphanumeric) {
            return true;
        }
        from = start.saturating_add(1);
    }
    false
}

fn pool_of(conn: &Connection, row: &TaskRow) -> Result<(i64, Vec<Candidate>)> {
    let born: i64 = conn.query_row("SELECT rowid FROM task WHERE id = ?1", [&row.id], |found| {
        found.get(0)
    })?;
    let mut statement = conn.prepare(
        "WITH RECURSIVE above (id) AS ( \
             SELECT ?1 UNION SELECT t.parent FROM task AS t JOIN above ON t.id = above.id WHERE t.parent IS NOT NULL), \
         below (id) AS ( \
             SELECT ?1 UNION SELECT t.id FROM task AS t JOIN below ON t.parent = below.id), \
         tree (id) AS ( \
             SELECT t.id FROM task AS t WHERE t.area = 0 AND t.id IN (SELECT id FROM above) \
                 AND (t.parent IS NULL OR t.parent IN (SELECT id FROM task WHERE area = 1)) \
             UNION SELECT t.id FROM task AS t JOIN tree ON t.parent = tree.id) \
         SELECT t.id, t.rowid, t.state, t.title, t.holder FROM task AS t \
         WHERE t.id IN (SELECT id FROM tree) AND t.id NOT IN (SELECT id FROM above) \
           AND t.id NOT IN (SELECT id FROM below) AND t.state <> 'closed' ORDER BY t.rowid",
    )?;
    let found = statement
        .query_map([&row.id], |found| {
            Ok(Candidate {
                id: found.get(0)?,
                born: found.get(1)?,
                state: found.get(2)?,
                title: found.get(3)?,
                holder: found.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok((born, found))
}

/// The current memories of a task as `(number, title and body)`.
fn memories_of(conn: &Connection, task: &str) -> Result<Vec<(i64, String)>> {
    let mut statement = conn.prepare(
        "SELECT id, title || char(10) || body FROM memory WHERE task = ?1 AND state = 'current' ORDER BY id",
    )?;
    let found = statement
        .query_map([task], |found| Ok((found.get(0)?, found.get(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(found)
}

/// Where the closing names `step`, when it does: the reason, a memory of the task or a memory of the step.
fn named_by(
    conn: &Connection,
    row: &TaskRow,
    close: &CloseTask<'_>,
    step: &str,
) -> Result<Option<String>> {
    if names(close.reason, step) {
        return Ok(Some("the reason".to_owned()));
    }
    for (number, text) in memories_of(conn, &row.id)? {
        if names(&text, step) {
            return Ok(Some(format!("memory #{number} of this task")));
        }
    }
    for (number, text) in memories_of(conn, step)? {
        if names(&text, &row.id) {
            return Ok(Some(format!("memory #{number} of the step")));
        }
    }
    Ok(None)
}

/// The tasks a list of answers points at, which must be live tasks of the work; each one once.
fn answered(
    conn: &Connection,
    info: &AgentInfo,
    pool: &[Candidate],
    tokens: &[&str],
    option: &str,
) -> Result<Vec<TaskRow>> {
    let mut rows: Vec<TaskRow> = Vec::new();
    for token in tokens {
        let found = task::find(conn, info, token)
            .ok()
            .filter(|found| pool.iter().any(|one| one.id == found.id));
        let Some(found) = found else {
            return Err(Error::Usage(format!(
                "{option} {}: that is not a live task of the work being closed; the steps you can answer for are the ones that kioku shows when it stops",
                escape_line(token)
            )));
        };
        if !rows.iter().any(|one| one.id == found.id) {
            rows.push(found);
        }
    }
    Ok(rows)
}

fn describe(candidate: &Candidate) -> String {
    let mut text = format!(
        "{} | {} | {}",
        candidate.id,
        candidate.state,
        escape_line(&candidate.title)
    );
    if let Some(holder) = &candidate.holder {
        write!(text, " | held by {}", escape_line(holder)).ok();
    }
    text
}

/// The words of the stop: what was not closed, the steps to answer for, the ones shown beside them, how many more the
/// work has and how to answer.
fn stop(row: &TaskRow, asks: &[(&Candidate, String)], sees: &[&Candidate]) -> String {
    let mut text = format!(
        "not closed {} | {} | it names live steps of its work; nothing was written\n",
        row.id,
        escape_line(&row.title)
    );
    let mut shown = 0_usize;
    for (candidate, source) in asks.iter().take(MOST_LINES) {
        writeln!(text, "ask {} | named in {source}", describe(candidate)).ok();
        shown = shown.saturating_add(1);
    }
    for candidate in sees.iter().take(MOST_LINES.saturating_sub(shown)) {
        writeln!(text, "see {}", describe(candidate)).ok();
        shown = shown.saturating_add(1);
    }
    let more = asks.len().saturating_add(sees.len()).saturating_sub(shown);
    if more > 0 {
        writeln!(text, "{more} more in the work").ok();
    }
    text.push_str(
        "answer for each ask line in the same command: --also <step> closes it too, with the same proof; --keep <step> leaves it alive; --keep-all leaves every step alive",
    );
    text
}

/// Decides what closing `row` goes on with. It checks the answers, stops when an older step of the work that the closing
/// names is not answered, and checks the steps that close together with the task.
///
/// # Errors
/// Returns a usage error for an answer that does not point at a live task of the work or for answers given while
/// abandoning, the stop itself when an older step is not answered, and a refusal when a step that would close together
/// with the task is held by another agent, has live children, is in a drawer the caller may not write in, or has a commit
/// that does not exist.
pub(crate) fn plan(
    conn: &Connection,
    info: &AgentInfo,
    row: &TaskRow,
    close: &CloseTask<'_>,
    where_to: (&Path, Option<&str>),
) -> Result<Plan> {
    let given = !close.also.is_empty() || !close.keep.is_empty() || close.keep_all;
    if close.result != "done" {
        if given {
            return Err(Error::Usage(
                "--also, --keep and --keep-all go only with --done: abandoning a task never stops and has nothing to answer"
                    .to_owned(),
            ));
        }
        return Ok(Plan::default());
    }
    let (born, pool) = pool_of(conn, row)?;
    let also = answered(conn, info, &pool, close.also, "--also")?;
    let keep = answered(conn, info, &pool, close.keep, "--keep")?;
    if let Some(both) = also
        .iter()
        .find(|one| keep.iter().any(|other| other.id == one.id))
    {
        return Err(Error::Usage(format!(
            "{} is given with --also and with --keep; choose one",
            both.id
        )));
    }
    let is_answered =
        |id: &str| close.keep_all || also.iter().chain(keep.iter()).any(|one| one.id == id);
    let mut asks: Vec<(&Candidate, String)> = Vec::new();
    let mut sees: Vec<&Candidate> = Vec::new();
    for candidate in pool.iter().filter(|one| !is_answered(&one.id)) {
        match named_by(conn, row, close, &candidate.id)? {
            Some(source) if candidate.born < born => asks.push((candidate, source)),
            _ => sees.push(candidate),
        }
    }
    if !asks.is_empty() {
        return Err(Error::Asked(stop(row, &asks, &sees)));
    }
    let (home, proof) = where_to;
    for step in &also {
        task::check_may_write(conn, info, step)?;
        if let Some(holder) = step.holder.as_deref().filter(|holder| *holder != info.name) {
            return Err(task::held_by(&step.id, holder));
        }
        let children: i64 = conn.query_row(
            "SELECT count(*) FROM task WHERE parent = ?1 AND state <> 'closed'",
            [&step.id],
            |found| found.get(0),
        )?;
        if children > 0 {
            return Err(Error::Refused(format!(
                "step {} has live children, so it cannot be closed together with {}; close them first or answer --keep {}",
                step.id, row.id, step.id
            )));
        }
        crate::repo_commit::check_close(conn, home, step, "done", proof)?;
    }
    Ok(Plan { also })
}

impl Plan {
    /// Closes the steps that close together with the task, with the same proof and a reason that names the task, and
    /// returns their ids.
    pub(crate) fn close_together(
        &self,
        conn: &Connection,
        caller: &str,
        closing: &str,
        reason: &str,
        proof: Option<&str>,
    ) -> Result<Vec<String>> {
        let why = format!("closed together with {closing}: {reason}");
        for step in &self.also {
            Step {
                result: Some("done"),
                reason: Some(&why),
                proof,
                ..Step::new(&step.id, caller, "close")
            }
            .write(conn)?;
        }
        Ok(self.also.iter().map(|step| step.id.clone()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn an_id_is_a_name_only_as_a_whole_word() {
        assert!(names("see home-ab12", "home-ab12"));
        assert!(names("home-ab12.", "home-ab12"));
        assert!(names("(home-ab12)", "home-ab12"));
        assert!(names("x home-ab12-", "home-ab12"));
        assert!(!names("xhome-ab12", "home-ab12"));
        assert!(!names("home-ab12z", "home-ab12"));
        assert!(!names("a-home-ab12", "home-ab12"));
        assert!(names("a-home-ab12 and home-ab12", "home-ab12"));
        assert!(!names("", "home-ab12"));
    }
}
