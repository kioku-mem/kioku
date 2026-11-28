//! Helpers for the tests of quiet tasks: a house where tasks are born old, and a look at them at an hour of the test.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::house::Temp;
use crate::tasks::{TestResult, ready, scalar};
use kioku_core::search::Scope;
use kioku_core::{IdleTasks, Idled, Store};
use rusqlite::Connection;
use std::error::Error;

/// A house like the one of the tasks tests, where a task is born with no event of its own, so that its past is the one
/// the test writes.
pub fn quiet_house() -> Result<(Temp, Connection), Box<dyn Error>> {
    let (temp, conn) = ready()?;
    conn.execute_batch("DROP TRIGGER task_opened_event")?;
    Ok((temp, conn))
}

/// The hour that is `days` days (a number with decimals when needed) from the database's now, as the database writes it.
pub fn later(conn: &Connection, days: &str) -> Result<String, Box<dyn Error>> {
    scalar(
        conn,
        &format!("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '{days} days')"),
    )
}

/// The rules that make an event or a memory carry the date of the database, taken out of a house that is told a past.
const DROP_THE_DATE_RULES: &str = "DROP TRIGGER IF EXISTS event_dated_by_database; DROP TRIGGER IF EXISTS memory_dated_by_database";

/// A task that was opened `days` days ago, with its event of that day.
pub fn old_task(conn: &Connection, id: &str, title: &str, by: &str, days: i64) -> TestResult {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    conn.execute_batch(DROP_THE_DATE_RULES)?;
    conn.execute_batch(&format!(
        "INSERT INTO task (id, drawer, title, why, created_by, created_at) \
         VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', '{by}', strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{days} days'));
         INSERT INTO event (at, agent, action, task) \
         VALUES (strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{days} days'), '{by}', 'opened', '{id}');"
    ))?;
    Ok(())
}

/// A question about a task that was written `days` days ago: the rules of the date are taken out of this house first.
pub fn old_question(conn: &Connection, id: &str, by: &str, days: i64) -> TestResult {
    conn.execute_batch(DROP_THE_DATE_RULES)?;
    conn.execute_batch("DROP TRIGGER IF EXISTS event_asked_dated_by_database")?;
    conn.execute_batch(&format!(
        "INSERT INTO event (at, agent, action, task, detail) \
         VALUES (strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{days} days'), '{by}', 'asked', '{id}', '{}')",
        kioku_core::idle::QUESTION
    ))?;
    Ok(())
}

/// Looks at the quiet tasks of a drawer as `agent`, at the hour `now`.
pub fn look(
    temp: &Temp,
    agent: &str,
    drawer: &str,
    (days, mark, limit): (i64, bool, usize),
    now: &str,
) -> Result<Idled, Box<dyn Error>> {
    let mut store = Store::open(temp.path())?;
    let request = IdleTasks {
        scope: Scope::Drawer(drawer),
        days,
        mark,
        limit,
    };
    Ok(store.idle_tasks(agent, &request, now)?)
}

/// The ids of the tasks a look found, in order.
pub fn ids(idled: &Idled) -> String {
    idled
        .tasks
        .iter()
        .map(|task| task.id.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

/// An event of a task that happened `days` days ago.
pub fn old_event(conn: &Connection, id: &str, by: &str, action: &str, days: i64) -> TestResult {
    conn.execute_batch(DROP_THE_DATE_RULES)?;
    conn.execute_batch(&format!(
        "INSERT INTO event (at, agent, action, task) \
         VALUES (strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{days} days'), '{by}', '{action}', '{id}')"
    ))?;
    Ok(())
}

/// The ids of the tasks a look found, in alphabetical order.
pub fn sorted(idled: &Idled) -> String {
    let mut found: Vec<&str> = idled.tasks.iter().map(|task| task.id.as_str()).collect();
    found.sort_unstable();
    found.join(",")
}
