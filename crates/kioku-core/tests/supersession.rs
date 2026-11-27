//! What the database refuses and records by itself when a memory is replaced, linked or given an origin.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use rusqlite::Connection;

fn refused(conn: &Connection, sql: &str, reason: &str) {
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

/// Adds `count` more memories by `ana`, numbered from 2.
fn more(conn: &Connection, count: u32) -> TestResult {
    for n in 2..count.saturating_add(2) {
        conn.execute_batch(&format!(
            "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Memory {n}', 'Body {n}', 'ana')"
        ))?;
    }
    Ok(())
}

fn supersede(old: i64, new: i64) -> String {
    format!(
        "INSERT INTO supersession (old, new, agent, reason) VALUES ({old}, {new}, 'bo', 'it changed')"
    )
}

fn link(a: i64, b: i64) -> String {
    format!("INSERT INTO link (a, b, agent) VALUES ({a}, {b}, 'bo')")
}

fn state(conn: &Connection, id: i64) -> Result<String, rusqlite::Error> {
    conn.query_row("SELECT state FROM memory WHERE id = ?1", [id], |r| r.get(0))
}

fn ready(extra: u32) -> Result<(Temp, Connection), Box<dyn std::error::Error>> {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    more(&conn, extra)?;
    Ok((temp, conn))
}

// a supersession marks the old memory as superseded, keeps the rest of it, and leaves its event.
#[test]
fn a_supersession_marks_the_old_memory_and_leaves_its_event() -> TestResult {
    let (_temp, conn) = ready(2)?;
    conn.execute_batch(&supersede(1, 2))?;
    assert_eq!(state(&conn, 1)?, "superseded");
    assert_eq!(state(&conn, 2)?, "current");
    assert_eq!(state(&conn, 3)?, "current");
    let (agent, reason, at): (String, String, String) = conn.query_row(
        "SELECT agent, reason, at FROM supersession WHERE old = 1 AND new = 2",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!((agent.as_str(), reason.as_str()), ("bo", "it changed"));
    assert_eq!(at.len(), 24, "{at}");
    let event: (String, String, i64, String) = conn.query_row(
        "SELECT agent, action, memory, detail FROM event WHERE action = 'superseded'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    assert_eq!(
        event,
        (
            "bo".to_owned(),
            "superseded".to_owned(),
            1,
            "by #2".to_owned()
        )
    );
    let title: String =
        conn.query_row("SELECT title FROM memory WHERE id = 1", [], |r| r.get(0))?;
    assert_eq!(title, "First title");
    Ok(())
}

// the state moves from current to superseded when a supersession is born, and in no other way.
#[test]
fn the_state_changes_only_when_a_supersession_is_born() -> TestResult {
    let (_temp, conn) = ready(2)?;
    refused(
        &conn,
        "UPDATE memory SET state = 'superseded' WHERE id = 3",
        "a memory cannot be changed",
    );
    refused(
        &conn,
        "UPDATE memory SET state = 'archived' WHERE id = 3",
        "a memory cannot be changed",
    );
    conn.execute_batch(&supersede(1, 2))?;
    for sql in [
        "UPDATE memory SET state = 'current' WHERE id = 1",
        "UPDATE memory SET state = 'archived' WHERE id = 1",
        "UPDATE memory SET title = 'x' WHERE id = 1",
        "UPDATE memory SET state = 'superseded' WHERE id = 2",
        "UPDATE memory SET state = 'superseded', title = 'x' WHERE id = 3",
        "DELETE FROM memory WHERE id = 1",
    ] {
        let reason = if sql.starts_with("DELETE") {
            "a memory cannot be deleted"
        } else {
            "a memory cannot be changed"
        };
        refused(&conn, sql, reason);
    }
    assert_eq!(state(&conn, 1)?, "superseded");
    assert_eq!(state(&conn, 2)?, "current");
    Ok(())
}

// a supersession of something already superseded, of itself, in a cycle, or out of thin air is refused.
#[test]
fn a_supersession_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready(3)?;
    refused(
        &conn,
        &supersede(1, 99),
        "a supersession needs two memories that exist",
    );
    refused(
        &conn,
        &supersede(99, 1),
        "a supersession needs two memories that exist",
    );
    refused(
        &conn,
        "INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ghost', 'why')",
        "unknown agent",
    );
    refused(&conn, &supersede(2, 2), "a memory cannot supersede itself");
    refused(
        &conn,
        "INSERT INTO supersession (old, new, agent, at, reason) VALUES (1, 2, 'bo', '2000-01-01T00:00:00.000Z', 'why')",
        "the date of a supersession is set by the database",
    );
    for reason in ["''", "'   '", &format!("'{}'", "x".repeat(1001))] {
        refused(
            &conn,
            &format!(
                "INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'bo', {reason})"
            ),
            "supersession_reason_is_given",
        );
    }
    conn.execute_batch(&supersede(1, 2))?;
    refused(
        &conn,
        &supersede(1, 3),
        "only a current memory can be superseded",
    );
    refused(
        &conn,
        &supersede(2, 1),
        "a supersession cannot make a cycle",
    );
    conn.execute_batch(&supersede(2, 3))?;
    refused(
        &conn,
        &supersede(3, 1),
        "a supersession cannot make a cycle",
    );
    refused(
        &conn,
        &supersede(3, 2),
        "a supersession cannot make a cycle",
    );
    let count: i64 = conn.query_row("SELECT count(*) FROM supersession", [], |r| r.get(0))?;
    assert_eq!(count, 2);
    Ok(())
}

// a supersession is a record: it is not changed and not deleted.
#[test]
fn a_supersession_cannot_be_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready(1)?;
    conn.execute_batch(&supersede(1, 2))?;
    refused(
        &conn,
        "DELETE FROM supersession",
        "a supersession cannot be deleted",
    );
    for change in [
        "reason = 'x'",
        "agent = 'ana'",
        "new = 1",
        "old = 2",
        "at = at",
    ] {
        refused(
            &conn,
            &format!("UPDATE supersession SET {change}"),
            "a supersession cannot be changed",
        );
    }
    Ok(())
}

// a link joins two current memories, smaller number first, signed by the database, once.
#[test]
fn a_link_is_signed_and_leaves_its_event() -> TestResult {
    let (_temp, conn) = ready(1)?;
    conn.execute_batch(&link(1, 2))?;
    let (a, b, agent, at): (i64, i64, String, String) =
        conn.query_row("SELECT a, b, agent, at FROM link", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
    assert_eq!((a, b, agent.as_str()), (1, 2, "bo"));
    assert_eq!(at.len(), 24, "{at}");
    let event: (String, i64, String) = conn.query_row(
        "SELECT agent, memory, detail FROM event WHERE action = 'linked'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!(event, ("bo".to_owned(), 1, "with #2".to_owned()));
    Ok(())
}

#[test]
fn a_link_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready(2)?;
    refused(&conn, &link(1, 99), "a link needs two memories that exist");
    refused(
        &conn,
        &link(99, 100),
        "a link needs two memories that exist",
    );
    refused(
        &conn,
        "INSERT INTO link (a, b, agent) VALUES (1, 2, 'ghost')",
        "unknown agent",
    );
    refused(&conn, &link(2, 2), "a memory cannot be linked to itself");
    refused(&conn, &link(2, 1), "a link names the smaller number first");
    refused(
        &conn,
        "INSERT INTO link (a, b, agent, at) VALUES (1, 2, 'bo', '2000-01-01T00:00:00.000Z')",
        "the date of a link is set by the database",
    );
    conn.execute_batch(&link(1, 2))?;
    refused(&conn, &link(1, 2), "these two memories are already linked");
    refused(&conn, &link(2, 1), "a link names the smaller number first");
    conn.execute_batch(&supersede(3, 2))?;
    refused(&conn, &link(1, 3), "only current memories can be linked");
    let count: i64 = conn.query_row("SELECT count(*) FROM link", [], |r| r.get(0))?;
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn a_link_cannot_be_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready(1)?;
    conn.execute_batch(&link(1, 2))?;
    refused(&conn, "DELETE FROM link", "a link cannot be deleted");
    for change in ["agent = 'ana'", "a = 2", "b = 1", "at = at"] {
        refused(
            &conn,
            &format!("UPDATE link SET {change}"),
            "a link cannot be changed",
        );
    }
    Ok(())
}

fn insert_with_origin(owner: &str, origin: &str) -> String {
    format!(
        "INSERT INTO memory (drawer, kind, title, body, owner, origin) VALUES ('home', 'lesson', 'First title', 'First body', '{owner}', '{origin}')"
    )
}

// an origin is a number from the old store, or the copy that adopting makes; nothing else.
#[test]
fn an_origin_has_one_of_two_forms() -> TestResult {
    let (_temp, conn) = ready(0)?;
    conn.execute_batch(&insert_with_origin("ana", "engram:5199"))?;
    conn.execute_batch(&insert_with_origin("ana", "engram:123456789012345678"))?;
    for bad in [
        "",
        "foo:1",
        "engram:",
        "engram:12a",
        "ENGRAM:1",
        "engram: 1",
        "engram:1234567890123456789",
        "adopted:",
        "adopted:ana#",
        "adopted:ana#x",
    ] {
        refused(
            &conn,
            &insert_with_origin("bo", bad),
            "a memory origin is engram:<number>",
        );
    }
    Ok(())
}

#[test]
fn an_adopted_origin_must_describe_a_real_copy() -> TestResult {
    let (_temp, conn) = ready(0)?;
    let reason = "a memory origin is engram:<number>";
    conn.execute_batch(&insert_with_origin("bo", "adopted:ana#1"))?;
    for (owner, origin) in [
        ("bo", "adopted:ana#99"),
        ("bo", "adopted:bo#1"),
        ("bo", "adopted:ana#01"),
        ("bo", "adopted:ana#1x"),
        ("bo", "adopted:ana#1#1"),
        ("ana", "adopted:ana#1"),
        ("pat", "adopted:ana#2"),
    ] {
        refused(&conn, &insert_with_origin(owner, origin), reason);
    }
    refused(
        &conn,
        "INSERT INTO memory (drawer, kind, title, body, owner, origin) VALUES ('home', 'lesson', 'First title', 'Another body', 'bo', 'adopted:ana#1')",
        reason,
    );
    refused(
        &conn,
        "INSERT INTO memory (drawer, kind, title, body, owner, origin) VALUES ('home', 'decision', 'First title', 'First body', 'bo', 'adopted:ana#1')",
        reason,
    );
    Ok(())
}

// adopting happens once for each owner; an old-store number is held once by an owner while it is current.
#[test]
fn an_adopted_copy_and_a_current_engram_origin_are_held_once_by_each_owner() -> TestResult {
    let (_temp, conn) = ready(0)?;
    let once = "UNIQUE constraint failed: memory.owner, memory.origin";
    conn.execute_batch(&insert_with_origin("bo", "adopted:ana#1"))?;
    refused(&conn, &insert_with_origin("bo", "adopted:ana#1"), once);
    conn.execute_batch(&insert_with_origin("ana", "engram:7"))?;
    refused(&conn, &insert_with_origin("ana", "engram:7"), once);
    conn.execute_batch(&insert_with_origin("bo", "engram:7"))?;
    conn.execute_batch(&supersede(3, 4))?;
    conn.execute_batch(&insert_with_origin("ana", "engram:7"))?;
    Ok(())
}

// the origin of a memory that is written is not changed.
#[test]
fn the_origin_of_a_written_memory_is_not_changed() -> TestResult {
    let (_temp, conn) = ready(0)?;
    conn.execute_batch(&insert_with_origin("ana", "engram:5"))?;
    for change in ["origin = 'engram:6'", "origin = NULL"] {
        refused(
            &conn,
            &format!("UPDATE memory SET {change} WHERE id = 2"),
            "a memory cannot be changed",
        );
    }
    refused(
        &conn,
        "UPDATE memory SET origin = 'engram:9' WHERE id = 1",
        "a memory cannot be changed",
    );
    Ok(())
}
