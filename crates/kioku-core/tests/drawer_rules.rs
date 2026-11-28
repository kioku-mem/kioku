//! What the database refuses about folders, aliases and descriptions of drawers, written to without going
//! through the program.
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

/// A house with the drawers `app` and `dos`, and a raw connection to it.
fn house_with_drawers(temp: &Temp) -> Result<Connection, Box<dyn std::error::Error>> {
    let mut store = temp.house()?;
    store.add_drawer("app", "projects/app", None)?;
    store.add_drawer("dos", "projects/dos", None)?;
    temp.raw()
}

fn folder(drawer: &str, path: &str) -> String {
    format!("INSERT INTO drawer_folder (drawer, path) VALUES ('{drawer}', '{path}')")
}

fn count(conn: &Connection, sql: &str) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(conn.query_row(sql, [], |row| row.get(0))?)
}

#[test]
fn a_folder_path_is_clean() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    for path in [
        "/abs", "../up", "a/../b", "a//b", "a/", "./a", "a/./b", "a\\b", "",
    ] {
        refused(&conn, &folder("dos", path), "drawer_folder_path_has_a_form");
    }
    assert_eq!(count(&conn, "SELECT count(*) FROM drawer_folder")?, 0);
    conn.execute_batch(&folder("dos", "misc/x"))?;
    assert_eq!(count(&conn, "SELECT count(*) FROM drawer_folder")?, 1);
    Ok(())
}

#[test]
fn a_folder_belongs_to_one_drawer() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    conn.execute_batch(&folder("dos", "misc/x"))?;
    refused(
        &conn,
        &folder("app", "misc/x"),
        "UNIQUE constraint failed: drawer_folder.path",
    );
    refused(
        &conn,
        &folder("dos", "misc/x"),
        "UNIQUE constraint failed: drawer_folder.path",
    );
    Ok(())
}

#[test]
fn a_folder_is_not_the_root_of_a_drawer_or_of_the_house() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    for (drawer, path) in [
        ("dos", "projects/app"),
        ("app", "projects/app"),
        ("dos", "."),
    ] {
        refused(
            &conn,
            &folder(drawer, path),
            "a folder cannot be the root of a drawer",
        );
    }
    Ok(())
}

#[test]
fn the_personal_drawer_has_no_folders() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    for drawer in ["personal", "system"] {
        refused(
            &conn,
            &folder(drawer, "misc/p"),
            "the personal and the internal drawers have no folders",
        );
    }
    Ok(())
}

#[test]
fn a_folder_belongs_to_a_drawer_that_exists() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    refused(&conn, &folder("nowhere", "misc/x"), "unknown drawer");
    Ok(())
}

#[test]
fn a_folder_goes_away_but_is_never_moved_to_another_drawer() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    conn.execute_batch(&folder("dos", "misc/x"))?;
    for change in [
        "drawer = 'app'",
        "drawer = 'personal'",
        "path = 'misc/y'",
        "path = 'projects/app'",
    ] {
        refused(
            &conn,
            &format!("UPDATE drawer_folder SET {change} WHERE path = 'misc/x'"),
            "a folder cannot be changed",
        );
    }
    conn.execute_batch("DELETE FROM drawer_folder WHERE path = 'misc/x'")?;
    assert_eq!(count(&conn, "SELECT count(*) FROM drawer_folder")?, 0);
    Ok(())
}

#[test]
fn the_root_of_a_new_drawer_is_not_the_folder_of_another() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    conn.execute_batch(&folder("dos", "misc/x"))?;
    refused(
        &conn,
        "INSERT INTO drawer (id, name, class, path) VALUES ('zz', 'zz', 'repo', 'misc/x')",
        "the root of a drawer cannot be a folder of another drawer",
    );
    conn.execute_batch(
        "INSERT INTO drawer (id, name, class, path) VALUES ('zz', 'zz', 'repo', 'misc/z')",
    )?;
    Ok(())
}

#[test]
fn the_personal_and_the_internal_drawers_take_no_alias() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    for drawer in ["personal", "system"] {
        refused(
            &conn,
            &format!("INSERT INTO drawer_alias (alias, drawer) VALUES ('pp', '{drawer}')"),
            "the personal and the internal drawers take no alias",
        );
    }
    conn.execute_batch("INSERT INTO drawer_alias (alias, drawer) VALUES ('ap', 'app')")?;
    Ok(())
}

fn describe(text: &str) -> String {
    format!("UPDATE drawer SET description = '{text}' WHERE id = 'app'")
}

#[test]
fn a_description_has_three_lines_at_most() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    conn.execute_batch(&describe("a'||char(10)||'b'||char(10)||'c"))?;
    refused(
        &conn,
        &describe("a'||char(10)||'b'||char(10)||'c'||char(10)||'d"),
        "a description has at most 3 lines",
    );
    refused(
        &conn,
        "INSERT INTO drawer (id, name, class, path, description) VALUES ('zz', 'zz', 'repo', 'misc/z', 'a'||char(10)||'b'||char(10)||'c'||char(10)||'d')",
        "a description has at most 3 lines",
    );
    Ok(())
}

#[test]
fn a_line_of_a_description_has_120_letters_at_most() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    let wide = "\u{f1}".repeat(120);
    conn.execute_batch(&describe(&format!("short'||char(10)||'{wide}")))?;
    let stored = count(
        &conn,
        "SELECT count(*) FROM drawer WHERE id = 'app' AND length(description) = 126",
    )?;
    assert_eq!(stored, 1);
    for text in [
        format!("{wide}\u{f1}"),
        format!("{wide}'||char(10)||'{wide}'||char(10)||'{wide}\u{f1}"),
        format!("{wide}\u{f1}'||char(10)||'short"),
    ] {
        refused(
            &conn,
            &describe(&text),
            "a line of a description has at most 120 letters",
        );
    }
    refused(
        &conn,
        &format!(
            "INSERT INTO drawer (id, name, class, path, description) VALUES ('zz', 'zz', 'repo', 'misc/z', '{wide}\u{f1}')"
        ),
        "a line of a description has at most 120 letters",
    );
    Ok(())
}

#[test]
fn a_description_is_not_blank_and_the_drawer_keeps_the_rest() -> TestResult {
    let temp = Temp::new()?;
    let conn = house_with_drawers(&temp)?;
    refused(&conn, &describe("  "), "drawer_description_is_given");
    conn.execute_batch(&describe("Plans"))?;
    refused(
        &conn,
        "UPDATE drawer SET path = 'x/y' WHERE id = 'app'",
        "a drawer id, class and path cannot change",
    );
    Ok(())
}
