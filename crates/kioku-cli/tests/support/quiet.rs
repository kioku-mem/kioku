//! Helpers for the tests of quiet tasks that run the executable from outside: tasks that were opened days ago.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::Sandbox;
use std::error::Error;

fn past(days: i64) -> String {
    format!("strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{days} days')")
}

/// The rules that make an event or a memory carry the date of the database, taken out of a house that is told a
/// past.
const DROP_THE_DATE_RULES: &str = "DROP TRIGGER IF EXISTS event_dated_by_database; DROP TRIGGER IF EXISTS memory_dated_by_database";

/// A task that was opened `days` days ago by `by`, with its event of that day. The rule that writes the event of an
/// opened task is taken out of the house of the test, so that the past is the one the test writes.
pub fn old_task(
    sandbox: &Sandbox,
    id: &str,
    title: &str,
    by: &str,
    days: i64,
) -> Result<(), Box<dyn Error>> {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    let when = past(days);
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS task_opened_event")?;
    raw.execute_batch(DROP_THE_DATE_RULES)?;
    raw.execute_batch(&format!(
        "INSERT INTO task (id, drawer, title, why, created_by, created_at) \
         VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', '{by}', {when});
         INSERT INTO event (at, agent, action, task) VALUES ({when}, '{by}', 'opened', '{id}');"
    ))?;
    Ok(())
}

/// A task that `holder` took `days` days ago, after it was opened `days` days ago too.
pub fn old_held_task(
    sandbox: &Sandbox,
    id: &str,
    title: &str,
    holder: &str,
    days: i64,
) -> Result<(), Box<dyn Error>> {
    old_task(sandbox, id, title, holder, days)?;
    let when = past(days);
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS task_step_event")?;
    raw.execute_batch(DROP_THE_DATE_RULES)?;
    raw.execute_batch(&format!(
        "INSERT INTO task_step (task, agent, action, at) VALUES ('{id}', '{holder}', 'take', {when});
         INSERT INTO event (at, agent, action, task) VALUES ({when}, '{holder}', 'taken', '{id}');"
    ))?;
    Ok(())
}

/// How many questions are written.
pub fn asked(sandbox: &Sandbox) -> Result<i64, Box<dyn Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT count(*) FROM event WHERE action = 'asked'",
        [],
        |row| row.get(0),
    )?)
}

/// A task that was opened `days` days ago with the mark of an idea (1) or of the parent of the ideas (2) and, when
/// `name` is given, with a short name.
pub fn old_marked_task(
    sandbox: &Sandbox,
    id: &str,
    title: &str,
    (idea, name): (i64, Option<&str>),
    days: i64,
) -> Result<(), Box<dyn Error>> {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    let when = past(days);
    let name = name.map_or_else(|| "NULL".to_owned(), |name| format!("'{name}'"));
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS task_opened_event")?;
    raw.execute_batch(DROP_THE_DATE_RULES)?;
    raw.execute_batch(&format!(
        "INSERT INTO task (id, drawer, title, why, created_by, created_at, idea, name) \
         VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', 'ana', {when}, {idea}, {name});
         INSERT INTO event (at, agent, action, task) VALUES ({when}, 'ana', 'opened', '{id}');"
    ))?;
    Ok(())
}
