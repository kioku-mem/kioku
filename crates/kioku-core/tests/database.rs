//! What the database refuses by itself, written to without going through the program.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot
//! hide behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use rusqlite::Connection;

/// The statement must fail, and the failure must be the rule `reason` names, not some other rule.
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

fn insert(columns: &str, values: &str) -> String {
    format!("INSERT INTO memory ({columns}) VALUES ({values})")
}

// nothing is erased and nothing is overwritten.
#[test]
fn a_memory_cannot_be_deleted_or_changed() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    refused(
        &conn,
        "DELETE FROM memory WHERE id = 1",
        "a memory cannot be deleted",
    );
    for change in [
        "title = 'x'",
        "body = 'x'",
        "owner = 'bo'",
        "drawer = 'personal'",
        "state = 'superseded'",
        "created_at = '2000-01-01T00:00:00.000Z'",
        "uid = 'x'",
        "kind = 'task'",
        "commit_hash = NULL",
        "origin = 'engram:1'",
    ] {
        refused(
            &conn,
            &format!("UPDATE memory SET {change} WHERE id = 1"),
            "a memory cannot be changed",
        );
    }
    let title: String =
        conn.query_row("SELECT title FROM memory WHERE id = 1", [], |r| r.get(0))?;
    assert_eq!(title, "First title");
    Ok(())
}

#[test]
fn an_event_cannot_be_deleted_or_changed_and_saving_leaves_one() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    let (agent, action, memory): (String, String, i64) =
        conn.query_row("SELECT agent, action, memory FROM event", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    assert_eq!(
        (agent.as_str(), action.as_str(), memory),
        ("ana", "saved", 1)
    );
    refused(&conn, "DELETE FROM event", "an event cannot be deleted");
    refused(
        &conn,
        "UPDATE event SET agent = 'bo'",
        "an event cannot be changed",
    );
    refused(
        &conn,
        "UPDATE event SET at = '2000-01-01T00:00:00.000Z'",
        "an event cannot be changed",
    );
    Ok(())
}

// the kind comes from a closed list; a drawer or an owner that does not exist is refused.
#[test]
fn a_kind_a_drawer_or_an_owner_that_do_not_exist_are_refused() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    let columns = "drawer, kind, title, body, owner";
    for (values, reason) in [
        (
            "'home', 'poem', 't', 'b', 'ana'",
            "CHECK constraint failed: kind",
        ),
        (
            "'home', 'Lesson', 't', 'b', 'ana'",
            "CHECK constraint failed: kind",
        ),
        (
            "'home', '', 't', 'b', 'ana'",
            "CHECK constraint failed: kind",
        ),
        ("'nowhere', 'lesson', 't', 'b', 'ana'", "unknown drawer"),
        ("'home', 'lesson', 't', 'b', 'ghost'", "unknown owner"),
        (
            "'home', 'lesson', '', 'b', 'ana'",
            "CHECK constraint failed: trim(title)",
        ),
        (
            "'home', 'lesson', 't', '  ', 'ana'",
            "CHECK constraint failed: trim(body)",
        ),
    ] {
        refused(&conn, &insert(columns, values), reason);
    }
    Ok(())
}

// the state, the date and the global id are not the caller's to choose.
#[test]
fn a_memory_is_born_current_with_its_own_date_and_global_id() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    let columns = "drawer, kind, title, body, owner";
    refused(
        &conn,
        &insert(
            &format!("{columns}, state"),
            "'home', 'lesson', 't', 'b', 'ana', 'archived'",
        ),
        "a memory is born current",
    );
    refused(
        &conn,
        &insert(
            &format!("{columns}, uid"),
            "'home', 'lesson', 't', 'b', 'ana', 'abc-1'",
        ),
        "the global id is assigned by the database",
    );
    refused(
        &conn,
        &insert(
            &format!("{columns}, created_at"),
            "'home', 'lesson', 't', 'b', 'ana', 'yesterday'",
        ),
        "the date of a memory is set by the database",
    );
    conn.execute_batch(&insert(columns, "'home', 'lesson', 't', 'b', 'ana'"))?;
    let (state, uid, date): (String, String, String) = conn.query_row(
        "SELECT state, uid, created_at FROM memory WHERE id = 2",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!(state, "current");
    assert!(uid.ends_with("-2"), "{uid}");
    assert_eq!(date.len(), 24);
    Ok(())
}

// the global id starts with the id of the house and is never repeated.
#[test]
fn the_global_id_starts_with_the_house_id_and_is_unique_across_houses() -> TestResult {
    let (one, two) = (Temp::new()?, Temp::new()?);
    let (_a, _b) = (one.house()?, two.house()?);
    let id_of = |temp: &Temp| -> Result<(String, String), Box<dyn std::error::Error>> {
        let conn = temp.raw()?;
        let house: String =
            conn.query_row("SELECT value FROM meta WHERE key = 'house_id'", [], |r| {
                r.get(0)
            })?;
        let uid: String =
            conn.query_row("SELECT uid FROM memory WHERE id = 1", [], |r| r.get(0))?;
        Ok((house, uid))
    };
    let (house_one, uid_one) = id_of(&one)?;
    let (house_two, uid_two) = id_of(&two)?;
    assert_eq!(house_one.len(), 32);
    assert!(
        house_one
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
    assert!(uid_one.starts_with(&house_one));
    assert!(uid_two.starts_with(&house_two));
    assert_ne!(house_one, house_two);
    assert_ne!(uid_one, uid_two);
    refused(
        &one.raw()?,
        "UPDATE meta SET value = 'short' WHERE key = 'house_id'",
        "CHECK constraint failed: key",
    );
    Ok(())
}

// a commit has the shape of a hash.
#[test]
fn a_commit_that_is_not_a_hash_is_refused() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    let columns = "drawer, kind, title, body, owner, commit_hash";
    for bad in [
        "'abc'",
        "'ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ'",
        "''",
        "'not a hash'",
    ] {
        refused(
            &conn,
            &insert(
                columns,
                &format!("'home', 'lesson', 't', 'b', 'ana', {bad}"),
            ),
            "CHECK constraint failed: commit_hash",
        );
    }
    let good = "a".repeat(40);
    conn.execute_batch(&insert(
        columns,
        &format!("'home', 'lesson', 't', 'b', 'ana', '{good}'"),
    ))?;
    Ok(())
}

// the path and the id of a drawer are clean.
#[test]
fn a_drawer_path_that_is_not_clean_is_refused() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    for path in [
        "/abs", "a/", "a//b", "./a", "a/./b", "..", "../a", "a/../b", "a/..", "",
    ] {
        refused(
            &conn,
            &format!(
                "INSERT INTO drawer (id, name, class, path) VALUES ('x', 'x', 'repo', '{path}')"
            ),
            "CHECK constraint failed: path",
        );
    }
    refused(
        &conn,
        "INSERT INTO drawer (id, name, class, path) VALUES ('x', 'x', 'repo', '.')",
        "CHECK constraint failed: (class = 'home')",
    );
    refused(
        &conn,
        "INSERT INTO drawer (id, name, class, path) VALUES ('x', 'x', 'repo', NULL)",
        "CHECK constraint failed: (class IN",
    );
    conn.execute_batch(
        "INSERT INTO drawer (id, name, class, path) VALUES ('ok', 'ok', 'repo', 'a/b')",
    )?;
    refused(
        &conn,
        "INSERT INTO drawer (id, name, class, path) VALUES ('dup', 'dup', 'repo', 'a/b')",
        "UNIQUE constraint failed: drawer.path",
    );
    let home_path: String =
        conn.query_row("SELECT path FROM drawer WHERE id = 'home'", [], |r| {
            r.get(0)
        })?;
    assert_eq!(home_path, ".");
    Ok(())
}

#[test]
fn a_drawer_id_or_alias_with_capitals_or_spaces_is_refused() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    for id in ["App", "my app", "-x", "", " a"] {
        refused(
            &conn,
            &format!(
                "INSERT INTO drawer (id, name, class, path) VALUES ('{id}', 'x', 'repo', 'p')"
            ),
            "CHECK constraint failed: length(id)",
        );
        refused(
            &conn,
            &format!("INSERT INTO drawer_alias (alias, drawer) VALUES ('{id}', 'home')"),
            "CHECK constraint failed: length(alias)",
        );
    }
    refused(
        &conn,
        "INSERT INTO drawer_alias (alias, drawer) VALUES ('home', 'home')",
        "an alias cannot be the id of a drawer",
    );
    refused(
        &conn,
        "INSERT INTO drawer_alias (alias, drawer) VALUES ('fine', 'nowhere')",
        "unknown drawer",
    );
    refused(
        &conn,
        "DELETE FROM drawer WHERE id = 'personal'",
        "a drawer cannot be deleted",
    );
    refused(
        &conn,
        "UPDATE drawer SET path = 'moved' WHERE id = 'home'",
        "a drawer id, class and path cannot change",
    );
    Ok(())
}

#[test]
fn the_house_has_one_owner_and_three_drawers_and_every_table_is_strict() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    refused(
        &conn,
        "INSERT INTO agent (name, kind) VALUES ('second', 'owner')",
        "UNIQUE constraint failed: agent.kind",
    );
    refused(
        &conn,
        "INSERT INTO agent (name, kind) VALUES ('Capital', 'agent')",
        "CHECK constraint failed: length(name)",
    );
    refused(
        &conn,
        "INSERT INTO agent (name, kind) VALUES ('x', 'robot')",
        "CHECK constraint failed: kind",
    );
    refused(
        &conn,
        "UPDATE agent SET kind = 'worker' WHERE name = 'ana'",
        "an agent cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM agent WHERE name = 'ana'",
        "an agent cannot be deleted",
    );
    let drawers: i64 = conn.query_row("SELECT count(*) FROM drawer", [], |r| r.get(0))?;
    assert_eq!(drawers, 3);
    // the search index is a virtual table and cannot be strict; neither can the tables it keeps for itself.
    let loose: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
         AND name NOT LIKE 'memory_fts%' AND name NOT LIKE 'memory_superseded_fts%' AND name NOT LIKE 'memory_archived_fts%' AND name NOT LIKE 'jot_fts%' AND name NOT LIKE 'task_fts%' AND sql NOT LIKE '%STRICT%'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(loose, 0);
    let health: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    assert_eq!(health, "ok");
    let broken: i64 = conn.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let version: String = conn.query_row(
        "SELECT value FROM meta WHERE key = 'schema_version'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(version, "25");
    Ok(())
}
