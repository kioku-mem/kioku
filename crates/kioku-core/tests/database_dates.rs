//! An event or a memory written by hand carries the date of the database or is refused, in every action of an event,
//! so that the lists that go by dates cannot be fooled. What the program writes carries the date of the database by
//! itself and is not touched.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use rusqlite::Connection;
use tasks::{TestResult, ready, refused, scalar, task};

const EVENT: &str = "the date of an event is set by the database";
const MEMORY: &str = "the date of a memory is set by the database";
const QUESTION: &str = "the date of a question is set by the database";

/// The dates that are not the one of the database: the future, the past, text that is not a date, and today at an
/// hour the database does not have.
const FUTURE: &str = "'2999-01-01T00:00:00.000Z'";
const PAST: &str = "'2000-01-01T00:00:00.000Z'";
const TEXT: &str = "'banana'";
const TODAY: &str = "strftime('%Y-%m-%dT00:00:00.123Z', 'now')";

/// Every action of an event, with the columns it needs besides the agent: a task, a memory, or nothing.
const ACTIONS: [(&str, &str); 22] = [
    ("opened", "task"),
    ("taken", "task"),
    ("parked", "task"),
    ("noted", "task"),
    ("closed", "task"),
    ("reopened", "task"),
    ("moved", "task"),
    ("edited", "task"),
    ("handed", "task"),
    ("stuck", "task"),
    ("unstuck", "task"),
    ("child_out", "task"),
    ("child_in", "task"),
    ("after_added", "task"),
    ("after_dropped", "task"),
    ("saved", "memory"),
    ("superseded", "memory"),
    ("linked", "memory"),
    ("pinned", "memory"),
    ("jotted", "none"),
    ("reviewed", "none"),
    ("asked", "task"),
];

fn write(action: &str, needs: &str, date: Option<&str>) -> String {
    let (columns, values) = match needs {
        "task" => (
            "agent, action, task",
            format!("'ana', '{action}', 'home-aaaa'"),
        ),
        "memory" => ("agent, action, memory", format!("'ana', '{action}', 1")),
        _ => ("agent, action", format!("'ana', '{action}'")),
    };
    let detail = if action == "asked" {
        ", 'quiet for a while: is this task dead? close it or leave a note'"
    } else {
        ", 'by hand'"
    };
    match date {
        Some(date) => {
            format!("INSERT INTO event (at, {columns}, detail) VALUES ({date}, {values}{detail})")
        }
        None => format!("INSERT INTO event ({columns}, detail) VALUES ({values}{detail})"),
    }
}

fn events(conn: &Connection) -> Result<String, Box<dyn std::error::Error>> {
    scalar(conn, "SELECT count(*) FROM event")
}

// a row of an event written with a date that is not the one of the database is refused, whatever its action, and
// leaves nothing written; the question of a quiet task keeps its own rule and its own message.
#[test]
fn an_event_with_another_date_is_refused_in_every_action() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    let before = events(&conn)?;
    for (action, needs) in ACTIONS {
        let message = if action == "asked" { QUESTION } else { EVENT };
        for date in [FUTURE, PAST, TEXT, TODAY] {
            refused(&conn, &write(action, needs, Some(date)), message);
        }
    }
    assert_eq!(events(&conn)?, before);
    Ok(())
}

// the same row without a date carries the one of the database and is kept, in every action but the question, which
// has its own rules.
#[test]
fn an_event_without_a_date_carries_the_one_of_the_database() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    let mut kept = 0_i64;
    for (action, needs) in ACTIONS {
        let before = events(&conn)?;
        conn.execute_batch(&write(action, needs, None))?;
        kept += 1;
        assert_eq!(events(&conn)?, (before.parse::<i64>()? + 1).to_string());
    }
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM event WHERE detail IN ('by hand', 'quiet for a while: is this task dead? close it or leave a note')"
        )?,
        kept.to_string()
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM event WHERE at NOT GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'"
        )?,
        "0"
    );
    Ok(())
}

fn memory(date: &str) -> String {
    format!(
        "INSERT INTO memory (drawer, kind, title, body, owner, created_at) VALUES ('home', 'lesson', 'planted', 'planted body', 'ana', {date})"
    )
}

// a memory written with a date that is not the one of the database is refused; one without a date is kept with the
// date of the database.
#[test]
fn a_memory_with_another_date_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    let before = scalar(&conn, "SELECT count(*) FROM memory")?;
    for date in [FUTURE, PAST, TODAY, "'yesterday'"] {
        refused(&conn, &memory(date), MEMORY);
    }
    assert_eq!(scalar(&conn, "SELECT count(*) FROM memory")?, before);
    conn.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'kept', 'kept body', 'ana')",
    )?;
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM memory WHERE title = 'kept'")?,
        "1"
    );
    Ok(())
}

// the form of the date of a memory is still checked by the table, apart from the rule of the date: with that rule
// taken out, a date that is not a date is stopped by the check and one that has the form of a date gets in.
#[test]
fn the_form_of_the_date_of_a_memory_is_checked_apart_from_its_rule() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch("DROP TRIGGER memory_dated_by_database")?;
    refused(
        &conn,
        &memory("'yesterday'"),
        "CHECK constraint failed: created_at",
    );
    conn.execute_batch(&memory(PAST))?;
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM memory WHERE title = 'planted'")?,
        "1"
    );
    Ok(())
}

// the rules of the dates have the names that whoever rebuilds the table, or needs old dates, has to know.
#[test]
fn the_rules_of_the_dates_have_fixed_names() -> TestResult {
    let (_temp, conn) = ready()?;
    for (name, table) in [
        ("event_dated_by_database", "event"),
        ("memory_dated_by_database", "memory"),
    ] {
        assert_eq!(
            scalar(
                &conn,
                &format!(
                    "SELECT count(*) FROM sqlite_schema WHERE type = 'trigger' AND name = '{name}' AND tbl_name = '{table}'"
                )
            )?,
            "1",
            "{name}"
        );
    }
    Ok(())
}
