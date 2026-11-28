//! Helpers for the tests that write tasks into the database by hand, skipping the program.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::house::Temp;
use kioku_core::AgentKind;
use rusqlite::Connection;
use rusqlite::types::Value;
use std::error::Error;

pub type TestResult = Result<(), Box<dyn Error>>;

/// Runs `sql` and checks that the database refused it with the message of the rule `reason`.
pub fn refused(conn: &Connection, sql: &str, reason: &str) {
    let outcome = conn.execute_batch(sql);
    assert!(outcome.is_err(), "the database accepted: {sql}");
    let message = outcome.err().map_or_default(|e| e.to_string());
    assert!(
        message.contains(reason),
        "refused for another reason: {sql}
  wanted: {reason}
  got: {message}"
    );
}

/// A house with the owner `pat`, the agents `ana` and `bo`, the worker `wil`, the agent `kai` who may write in
/// the personal drawer, and the drawers `home`, `app` and `personal`.
pub fn ready() -> Result<(Temp, Connection), Box<dyn Error>> {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.add_agent("wil", AgentKind::Worker, false, &[])?;
    store.add_agent("kai", AgentKind::Agent, true, &[])?;
    store.add_drawer("app", "projects/app", None)?;
    drop(store);
    let conn = temp.raw()?;
    Ok((temp, conn))
}

fn drawer_of(id: &str) -> &str {
    id.rsplit_once('-').map_or(id, |(drawer, _)| drawer)
}

/// The statement that opens a task; the drawer is the one the id starts with.
pub fn task(id: &str, title: &str, by: &str) -> String {
    format!(
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('{id}', '{}', '{title}', 'Because it is needed', '{by}')",
        drawer_of(id)
    )
}

/// The statement that opens a child task in the drawer of its id.
pub fn child(id: &str, parent: &str, title: &str, by: &str) -> String {
    format!(
        "INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('{id}', '{}', '{parent}', '{title}', 'Because it is needed', '{by}')",
        drawer_of(id)
    )
}

/// The statement that opens a debt: a child that says what its parent left owing.
pub fn debt(id: &str, parent: &str, title: &str, by: &str) -> String {
    format!(
        "INSERT INTO task (id, drawer, parent, title, why, created_by, debt) VALUES ('{id}', '{}', '{parent}', '{title}', 'Because it is needed', '{by}', 1)",
        drawer_of(id)
    )
}

/// The statement for a step that needs nothing but the task, the agent and the action.
pub fn step(task: &str, agent: &str, action: &str) -> String {
    format!("INSERT INTO task_step (task, agent, action) VALUES ('{task}', '{agent}', '{action}')")
}

/// The statement that parks a task with its note.
pub fn park(task: &str, agent: &str, note: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, note) VALUES ('{task}', '{agent}', 'park', '{note}')"
    )
}

/// The statement that closes a task as abandoned.
pub fn abandon(task: &str, agent: &str, reason: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, result, reason) VALUES ('{task}', '{agent}', 'close', 'abandoned', '{reason}')"
    )
}

/// The statement that closes a task as done, with a commit as the proof.
pub fn finish(task: &str, agent: &str, reason: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, result, reason, proof) VALUES ('{task}', '{agent}', 'close', 'done', '{reason}', 'commit abc1234')"
    )
}

/// The statement that reopens a task.
pub fn reopen(task: &str, agent: &str, reason: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, reason) VALUES ('{task}', '{agent}', 'reopen', '{reason}')"
    )
}

/// The statement that edits one column of a task: the other three keep what the task has. `value` is a piece of SQL.
pub fn edit(task: &str, agent: &str, reason: &str, column: &str, value: &str) -> String {
    let pick = |name: &str| {
        if name == column {
            value.to_owned()
        } else {
            name.to_owned()
        }
    };
    format!(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name) \
         SELECT id, '{agent}', '{reason}', {}, {}, {}, {} FROM task WHERE id = '{task}'",
        pick("title"),
        pick("why"),
        pick("description"),
        pick("name")
    )
}

/// The statement that hands a task over to another agent.
pub fn hand(task: &str, agent: &str, to: &str, reason: &str) -> String {
    format!(
        "INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('{task}', '{agent}', '{to}', '{reason}')"
    )
}

/// One value, as text, from a query that gives one row; `-` stands for null.
pub fn scalar(conn: &Connection, sql: &str) -> Result<String, Box<dyn Error>> {
    let value: Value = conn.query_row(sql, [], |row| row.get(0))?;
    Ok(match value {
        Value::Null => "-".to_owned(),
        Value::Integer(n) => n.to_string(),
        Value::Real(x) => x.to_string(),
        Value::Text(text) => text,
        Value::Blob(_) => "blob".to_owned(),
    })
}

/// The state and the holder of a task, as `state holder`.
pub fn state(conn: &Connection, id: &str) -> Result<String, Box<dyn Error>> {
    scalar(
        conn,
        &format!("SELECT state || ' ' || coalesce(holder, '-') FROM task WHERE id = '{id}'"),
    )
}
