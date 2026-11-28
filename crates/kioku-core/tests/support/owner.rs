//! Helpers for the tests of the tasks that wait for the owner, written by hand into the database.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::tasks::scalar;
use rusqlite::Connection;
use std::error::Error;

/// Opens a task of the owner by hand, the way the program does: parked, held by the owner of the house, marked, with
/// its first note written by the one who opened it. The house of the tests has `pat` as its owner.
pub fn owner_task(conn: &Connection, id: &str, by: &str) -> Result<(), Box<dyn Error>> {
    conn.execute_batch(&format!(
        "INSERT INTO task (id, drawer, title, why, created_by, for_owner, state, holder) VALUES ('{id}', 'home', 'Ask about {id}', 'Because it is needed', '{by}', 1, 'parked', 'pat');
         INSERT INTO task_note (task, author, text, parking) VALUES ('{id}', '{by}', 'waiting for the owner', 1)"
    ))?;
    Ok(())
}

/// Saves a decision of the task written by `agent`, and returns its number.
pub fn decide(
    conn: &Connection,
    task: &str,
    agent: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    conn.execute_batch(&format!(
        "INSERT INTO memory (drawer, task, kind, title, body, owner) VALUES ('home', '{task}', 'decision', '{title}', 'The owner said: {title}', '{agent}')"
    ))?;
    scalar(conn, "SELECT max(id) FROM memory")
}

/// Saves a decision of the task written by `agent` and links it as the phrase that lets the next change pass.
pub fn phrase(
    conn: &Connection,
    task: &str,
    agent: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let number = decide(conn, task, agent, title)?;
    conn.execute_batch(&format!(
        "INSERT INTO owner_phrase (task, agent, memory) VALUES ('{task}', '{agent}', {number})"
    ))?;
    Ok(number)
}
