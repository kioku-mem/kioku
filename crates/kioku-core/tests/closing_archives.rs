//! Closing a task puts away what was only of use while it was being done: its memories of kind task are archived and its
//! pending jots are discarded. What was decided or learned stays, and so does what somebody still needs.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use rusqlite::Connection;
use std::error::Error;
use tasks::{TestResult, abandon, child, finish, park, ready, refused, reopen, scalar, step, task};

fn remember(conn: &Connection, task: &str, kind: &str) -> Result<i64, Box<dyn Error>> {
    conn.execute(
        "INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('app', ?2, 'Cobalt', 'some body', 'ana', ?1)",
        [task, kind],
    )?;
    Ok(conn.last_insert_rowid())
}

fn jot(conn: &Connection, task: &str) -> Result<i64, Box<dyn Error>> {
    conn.execute(
        "INSERT INTO jot (drawer, author, text, task) VALUES ('app', 'wil', 'cobalt clue', ?1)",
        [task],
    )?;
    Ok(conn.last_insert_rowid())
}

fn state_of(conn: &Connection, number: i64) -> Result<String, Box<dyn Error>> {
    scalar(
        conn,
        &format!("SELECT state FROM memory WHERE id = {number}"),
    )
}

/// How many memories each index finds, checking that every index agrees with its memories.
fn indexed(conn: &Connection) -> Result<[String; 2], Box<dyn Error>> {
    for index in ["memory_fts", "memory_superseded_fts", "memory_archived_fts"] {
        conn.execute_batch(&format!(
            "INSERT INTO {index} ({index}, rank) VALUES ('integrity-check', 1)"
        ))?;
    }
    let count = |index: &str| {
        scalar(
            conn,
            &format!("SELECT count(*) FROM {index} WHERE {index} MATCH 'cobalt'"),
        )
    };
    Ok([count("memory_fts")?, count("memory_archived_fts")?])
}

/// Makes the task `id` give its reason with the memory `number`.
fn decide(conn: &Connection, id: &str, number: i64) -> TestResult {
    conn.execute_batch(&format!(
        "INSERT INTO task (id, drawer, title, why, created_by, decision) \
         VALUES ('{id}', 'app', 'Comes from {number}', 'Because it is needed', 'ana', {number})"
    ))?;
    Ok(())
}

// done or abandoned, the memories of kind task go to the archive and the other kinds stay; other tasks are not touched.
#[test]
fn closing_archives_only_what_is_of_kind_task() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("app-9999", "Another", "ana"))?;
    let other = remember(&conn, "app-9999", "task")?;
    for (id, close) in [
        ("app-0001", finish("app-0001", "ana", "It works")),
        ("app-0002", abandon("app-0002", "ana", "Not needed")),
    ] {
        conn.execute_batch(&task(id, &format!("Work {id}"), "ana"))?;
        let cold = remember(&conn, id, "task")?;
        let kept = ["decision", "knowledge", "lesson"]
            .iter()
            .map(|kind| remember(&conn, id, kind))
            .collect::<Result<Vec<_>, _>>()?;
        conn.execute_batch(&close)?;
        assert_eq!(state_of(&conn, cold)?, "archived", "{id}");
        for number in kept {
            assert_eq!(state_of(&conn, number)?, "current", "{id}");
        }
    }
    assert_eq!(state_of(&conn, other)?, "current");
    assert_eq!(indexed(&conn)?, ["7", "2"]);
    Ok(())
}

// the pending jots of the task are discarded by who closes it, with their event; a reviewed one stays as it was.
#[test]
fn closing_discards_the_pending_jots_of_the_task() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("app-0001", "Work", "ana"))?;
    conn.execute_batch(&task("app-0002", "Another", "ana"))?;
    let pending = jot(&conn, "app-0001")?;
    let accepted = jot(&conn, "app-0001")?;
    let other = jot(&conn, "app-0002")?;
    conn.execute(
        "UPDATE jot SET state = 'accepted', reviewed_by = 'bo' WHERE id = ?1",
        [accepted],
    )?;
    conn.execute_batch(&finish("app-0001", "ana", "It works"))?;
    let all = "SELECT group_concat(id || ' ' || state || ' ' || coalesce(reviewed_by, '-'), ', ') FROM jot";
    assert_eq!(
        scalar(&conn, all)?,
        format!("{pending} discarded ana, {accepted} accepted bo, {other} unverified -")
    );
    assert_eq!(
        scalar(
            &conn,
            &format!(
                "SELECT agent FROM event WHERE action = 'reviewed' AND detail = 'jot #{pending} discarded'"
            )
        )?,
        "ana"
    );
    Ok(())
}

// a memory whose rule lives in a paper, or that is the reason of another live task, still counts.
#[test]
fn what_is_pinned_or_decides_a_live_task_stays() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("app-0001", "Work", "ana"))?;
    let pinned = remember(&conn, "app-0001", "task")?;
    let decides = remember(&conn, "app-0001", "task")?;
    conn.execute(
        "INSERT INTO pin (memory, paper, agent) VALUES (?1, 'docs/rules.md', 'ana')",
        [pinned],
    )?;
    decide(&conn, "app-0002", decides)?;
    conn.execute_batch(&finish("app-0001", "ana", "It works"))?;
    assert_eq!(state_of(&conn, pinned)?, "current");
    assert_eq!(state_of(&conn, decides)?, "current");
    // the live task closes too, and nothing holds the memory any more.
    conn.execute_batch(&finish("app-0002", "ana", "It works"))?;
    assert_eq!(state_of(&conn, decides)?, "archived");
    assert_eq!(state_of(&conn, pinned)?, "current");
    Ok(())
}

// the children close before their parent; a memory of a child that decides the parent is archived when the parent closes.
#[test]
fn a_child_that_closes_before_its_parent_leaves_nothing_behind() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("app-0001", "Seed", "ana"))?;
    let decides = remember(&conn, "app-0001", "task")?;
    decide(&conn, "app-0002", decides)?;
    conn.execute_batch(&child("app-0003", "app-0002", "Step", "ana"))?;
    let of_child = remember(&conn, "app-0003", "task")?;
    for id in ["app-0001", "app-0003", "app-0002"] {
        conn.execute_batch(&abandon(id, "ana", "Not needed"))?;
    }
    assert_eq!(state_of(&conn, of_child)?, "archived");
    assert_eq!(state_of(&conn, decides)?, "archived");
    Ok(())
}

// its own task does not hold a memory, even when it is the reason that the task gives.
#[test]
fn a_memory_that_decides_only_its_own_task_is_archived() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("app-0001", "Work", "ana"))?;
    let own = remember(&conn, "app-0001", "task")?;
    conn.execute_batch(&format!(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name, done_when, decision) \
         SELECT id, 'ana', 'Its reason', title, why, description, name, done_when, {own} FROM task WHERE id = 'app-0001'"
    ))?;
    conn.execute_batch(&finish("app-0001", "ana", "It works"))?;
    assert_eq!(state_of(&conn, own)?, "archived");
    Ok(())
}

// parking puts nothing away, and reopening brings nothing back.
#[test]
fn parking_archives_nothing_and_reopening_wakes_nothing() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("app-0001", "Work", "ana"))?;
    let cold = remember(&conn, "app-0001", "task")?;
    let clue = jot(&conn, "app-0001")?;
    let jot_state = format!("SELECT state FROM jot WHERE id = {clue}");
    conn.execute_batch(&step("app-0001", "ana", "take"))?;
    conn.execute_batch(&park("app-0001", "ana", "Later"))?;
    assert_eq!(state_of(&conn, cold)?, "current");
    assert_eq!(scalar(&conn, &jot_state)?, "unverified");
    conn.execute_batch(&finish("app-0001", "ana", "It works"))?;
    conn.execute_batch(&reopen("app-0001", "ana", "It came back"))?;
    assert_eq!(state_of(&conn, cold)?, "archived");
    assert_eq!(scalar(&conn, &jot_state)?, "discarded");
    let fresh = remember(&conn, "app-0001", "task")?;
    conn.execute_batch(&finish("app-0001", "ana", "Now it does"))?;
    assert_eq!(state_of(&conn, fresh)?, "archived");
    Ok(())
}

// by hand, only a memory of kind task of a closed task is archived, with nothing else changed, and it does not come back.
#[test]
fn the_database_archives_nothing_else() -> TestResult {
    let (_temp, conn) = ready()?;
    let rule = "a memory cannot be changed";
    conn.execute_batch(&task("app-0001", "Work", "ana"))?;
    conn.execute_batch(&task("app-0002", "Another", "ana"))?;
    let live = remember(&conn, "app-0002", "task")?;
    conn.execute_batch(&finish("app-0001", "ana", "It works"))?;
    let late = remember(&conn, "app-0001", "task")?;
    let lesson = remember(&conn, "app-0001", "lesson")?;
    conn.execute(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('app', 'task', 'Loose', 'some body', 'ana')",
        [],
    )?;
    let loose = conn.last_insert_rowid();
    for number in [live, lesson, loose] {
        refused(
            &conn,
            &format!("UPDATE memory SET state = 'archived' WHERE id = {number}"),
            rule,
        );
    }
    refused(
        &conn,
        &format!("UPDATE memory SET state = 'archived', title = 'Other' WHERE id = {late}"),
        rule,
    );
    refused(
        &conn,
        &format!("UPDATE memory SET state = 'superseded' WHERE id = {late}"),
        rule,
    );
    conn.execute_batch(&format!(
        "UPDATE memory SET state = 'archived' WHERE id = {late}"
    ))?;
    refused(
        &conn,
        &format!("UPDATE memory SET state = 'current' WHERE id = {late}"),
        rule,
    );
    Ok(())
}
