//! What the database refuses and records by itself about jots, workers and the personal drawer.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::AgentKind;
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

/// A house with the owner `pat`, the agents `ana` and `bo`, the worker `wil`, the agent `kai` who may write in
/// the personal drawer, and three memories by `ana`.
fn ready() -> Result<(Temp, Connection), Box<dyn std::error::Error>> {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.add_agent("wil", AgentKind::Worker, false, &[])?;
    store.add_agent("kai", AgentKind::Agent, true, &[])?;
    drop(store);
    let conn = temp.raw()?;
    for n in 2..4 {
        conn.execute_batch(&format!(
            "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Memory {n}', 'Body {n}', 'ana')"
        ))?;
    }
    Ok((temp, conn))
}

fn jot(drawer: &str, author: &str, text: &str) -> String {
    format!("INSERT INTO jot (drawer, author, text) VALUES ('{drawer}', '{author}', '{text}')")
}

fn text_of(conn: &Connection, sql: &str) -> Result<String, rusqlite::Error> {
    conn.query_row(sql, [], |row| row.get(0))
}

// a jot is born unverified, with its own numbers, the date of the database and an event in the history, and its
// words are indexed.
#[test]
fn a_jot_is_born_unverified_numbered_apart_and_leaves_its_event() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&jot("home", "wil", "first quartz note"))?;
    conn.execute_batch(&jot("home", "ana", "second note"))?;
    let (id, state, job, reviewed, at): (i64, String, Option<String>, Option<String>, String) =
        conn.query_row(
            "SELECT id, state, job, reviewed_by, created_at FROM jot WHERE author = 'wil'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    assert_eq!(
        (id, state.as_str(), job, reviewed),
        (1, "unverified", None, None)
    );
    assert_eq!(at.len(), 24, "{at}");
    let memories: i64 = conn.query_row("SELECT max(id) FROM memory", [], |r| r.get(0))?;
    assert_eq!(memories, 3);
    let event = text_of(
        &conn,
        "SELECT agent || '|' || action || '|' || coalesce(memory, '-') || '|' || detail FROM event WHERE action = 'jotted' ORDER BY id LIMIT 1",
    )?;
    assert_eq!(event, "wil|jotted|-|jot #1");
    let found = text_of(
        &conn,
        "SELECT group_concat(rowid) FROM jot_fts WHERE jot_fts MATCH 'quartz'",
    )?;
    assert_eq!(found, "1");
    Ok(())
}

// the database refuses a jot with no drawer, no author, no text, a state of its own, a bad job or a bad date.
#[test]
fn a_jot_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    refused(&conn, &jot("nowhere", "wil", "x"), "unknown drawer");
    refused(&conn, &jot("home", "nobody", "x"), "unknown author");
    for empty in ["''", "'   '", "char(10)", "char(9, 10, 13) || '  '"] {
        refused(
            &conn,
            &format!("INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', {empty})"),
            "jot_text_is_not_empty",
        );
    }
    refused(
        &conn,
        "INSERT INTO jot (drawer, author, text, state) VALUES ('home', 'wil', 'x', 'accepted')",
        "a jot is born unverified",
    );
    refused(
        &conn,
        "INSERT INTO jot (drawer, author, text, reviewed_by) VALUES ('home', 'wil', 'x', 'ana')",
        "a jot is born unverified",
    );
    for job in ["Night", "a b", "x!", "", &"j".repeat(65)] {
        refused(
            &conn,
            &format!(
                "INSERT INTO jot (drawer, author, text, job) VALUES ('home', 'wil', 'x', '{job}')"
            ),
            "jot_job_has_a_form",
        );
    }
    conn.execute_batch(&format!(
        "INSERT INTO jot (drawer, author, text, job) VALUES ('home', 'wil', 'x', 'night-run_2'), ('home', 'wil', 'x', '{}')",
        "j".repeat(64)
    ))?;
    refused(
        &conn,
        "INSERT INTO jot (drawer, author, text, created_at) VALUES ('home', 'wil', 'x', '2000-01-01')",
        "jot_date_has_a_form",
    );
    Ok(())
}

// a jot in the personal drawer needs an author the owner allowed there.
#[test]
fn a_jot_in_the_personal_drawer_needs_an_allowed_author() -> TestResult {
    let (_temp, conn) = ready()?;
    for author in ["bo", "wil"] {
        refused(
            &conn,
            &jot("personal", author, "x"),
            "only the owner and the agents the owner allowed write in the personal drawer",
        );
    }
    for author in ["pat", "kai"] {
        conn.execute_batch(&jot("personal", author, "private note"))?;
    }
    let count: i64 = conn.query_row("SELECT count(*) FROM jot", [], |r| r.get(0))?;
    assert_eq!(count, 2);
    Ok(())
}

// a jot is never deleted and never changed, except for its review.
#[test]
fn a_jot_cannot_be_deleted_or_changed() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&jot("home", "wil", "keep me"))?;
    refused(
        &conn,
        "DELETE FROM jot WHERE id = 1",
        "a jot cannot be deleted",
    );
    for change in [
        "text = 'x'",
        "author = 'bo'",
        "drawer = 'personal'",
        "job = 'x'",
        "created_at = '2000-01-01T00:00:00.000Z'",
        "id = 9",
    ] {
        refused(
            &conn,
            &format!("UPDATE jot SET {change} WHERE id = 1"),
            "a jot cannot be changed, only reviewed",
        );
    }
    assert_eq!(
        text_of(&conn, "SELECT text FROM jot WHERE id = 1")?,
        "keep me"
    );
    Ok(())
}

// a jot is reviewed once, from unverified to accepted or discarded, by an agent that is not a worker, and the
// review leaves its event.
#[test]
fn a_jot_is_reviewed_once_by_an_agent_that_is_not_a_worker() -> TestResult {
    let (_temp, conn) = ready()?;
    for text in ["one", "two", "three"] {
        conn.execute_batch(&jot("home", "wil", text))?;
    }
    let by = "a jot is reviewed by an agent that exists and is not a worker";
    for review in [
        "state = 'accepted'",
        "state = 'accepted', reviewed_by = 'wil'",
        "state = 'accepted', reviewed_by = 'nobody'",
        "state = 'discarded', reviewed_by = NULL",
    ] {
        refused(&conn, &format!("UPDATE jot SET {review} WHERE id = 1"), by);
    }
    let to = "a jot is reviewed from unverified to accepted or discarded, and no other way";
    for review in [
        "state = 'archived', reviewed_by = 'ana'",
        "reviewed_by = 'bo'",
        "state = 'unverified', reviewed_by = 'bo'",
    ] {
        refused(&conn, &format!("UPDATE jot SET {review} WHERE id = 1"), to);
    }
    conn.execute_batch("UPDATE jot SET state = 'accepted', reviewed_by = 'kai' WHERE id = 1")?;
    conn.execute_batch("UPDATE jot SET state = 'discarded', reviewed_by = 'pat' WHERE id = 2")?;
    let events = text_of(
        &conn,
        "SELECT group_concat(agent || '|' || detail, ';') FROM (SELECT agent, detail FROM event WHERE action = 'reviewed' ORDER BY id)",
    )?;
    assert_eq!(events, "kai|jot #1 accepted;pat|jot #2 discarded");
    let again = "a reviewed jot cannot change again";
    for review in [
        "state = 'unverified'",
        "state = 'discarded', reviewed_by = 'ana'",
        "reviewed_by = 'bo'",
    ] {
        refused(
            &conn,
            &format!("UPDATE jot SET {review} WHERE id = 1"),
            again,
        );
    }
    assert_eq!(
        text_of(&conn, "SELECT state || reviewed_by FROM jot WHERE id = 1")?,
        "acceptedkai"
    );
    assert_eq!(
        text_of(&conn, "SELECT state FROM jot WHERE id = 3")?,
        "unverified"
    );
    Ok(())
}

// a worker owns no memory, makes no replacement and no link, and has no permission for the personal drawer.
#[test]
fn a_worker_writes_no_memory_replacement_or_link_and_is_not_allowed_in_the_personal_drawer()
-> TestResult {
    let (_temp, conn) = ready()?;
    refused(
        &conn,
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 't', 'b', 'wil')",
        "a worker cannot own a memory",
    );
    refused(
        &conn,
        "INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'wil', 'by hand')",
        "a worker cannot replace a memory",
    );
    refused(
        &conn,
        "INSERT INTO link (a, b, agent) VALUES (1, 2, 'wil')",
        "a worker cannot link memories",
    );
    refused(
        &conn,
        "INSERT INTO agent (name, kind, personal) VALUES ('wol', 'worker', 1)",
        "a worker cannot be allowed in the personal drawer",
    );
    conn.execute_batch("INSERT INTO agent (name, kind, personal) VALUES ('wal', 'worker', 0)")?;
    let owned: i64 =
        conn.query_row("SELECT count(*) FROM memory WHERE owner = 'wil'", [], |r| {
            r.get(0)
        })?;
    assert_eq!(owned, 0);
    Ok(())
}

// the personal drawer has no folder, there is one only, and no drawer changes its class.
#[test]
fn the_personal_drawer_has_no_folder_and_no_drawer_becomes_personal() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(
        "INSERT INTO drawer (id, name, class, path) VALUES ('app', 'App', 'repo', 'projects/app')",
    )?;
    refused(
        &conn,
        "UPDATE drawer SET path = 'private' WHERE id = 'personal'",
        "a drawer id, class and path cannot change",
    );
    refused(
        &conn,
        "UPDATE drawer SET class = 'personal' WHERE id = 'app'",
        "a drawer id, class and path cannot change",
    );
    refused(
        &conn,
        "INSERT INTO drawer (id, name, class, path) VALUES ('mine', 'Mine', 'personal', 'private')",
        "CHECK constraint failed",
    );
    refused(
        &conn,
        "INSERT INTO drawer (id, name, class) VALUES ('second', 'Second', 'personal')",
        "UNIQUE constraint failed: drawer.class",
    );
    Ok(())
}
