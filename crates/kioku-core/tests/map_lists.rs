//! The closed lists of the map: the kinds of a thing, the kinds of a cable and the states of a cable. They are written once in
//! the code, with what each value means and an invented example, and they are the same as the lists in the checks of the
//! database, in both directions.

#[path = "support/house.rs"]
mod house;
#[path = "support/map.rs"]
mod map;

use kioku_core::{CABLE_KINDS, ListEntry, STATES, THING_KINDS};
use map::{TestResult, world};
use rusqlite::Connection;

/// The values that the check named `constraint` of `table` lists, as the database has them.
fn listed_in_the_database(
    conn: &Connection,
    table: &str,
    constraint: &str,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let sql: String = conn.query_row(
        "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = ?1",
        [table],
        |row| row.get(0),
    )?;
    let marker = format!("{constraint} CHECK (");
    let from = sql
        .find(&marker)
        .ok_or("the check is not in the table")?
        .saturating_add(marker.len());
    let rest = sql.get(from..).ok_or("the text of the table is cut")?;
    let end = rest.find("))").ok_or("the list is not closed")?;
    let inside = rest.get(..end).ok_or("the list is cut")?;
    let list = inside
        .split(" IN (")
        .nth(1)
        .ok_or("the check has no list")?;
    Ok(list
        .split(',')
        .map(|value| value.trim().trim_matches('\'').to_owned())
        .collect())
}

fn values(list: &[ListEntry]) -> Vec<String> {
    list.iter().map(|entry| entry.value.to_owned()).collect()
}

// the lists of the code and the lists of the checks have the same values, each one in the other, and in the same order.
#[test]
fn the_lists_of_the_code_are_the_lists_of_the_checks_of_the_database() -> TestResult {
    let (_temp, conn) = world()?;
    for (list, table, constraint) in [
        (&THING_KINDS[..], "thing", "thing_kind_is_listed"),
        (&CABLE_KINDS[..], "cable", "cable_kind_is_listed"),
        (&STATES[..], "cable", "cable_state_is_listed"),
    ] {
        let in_the_database = listed_in_the_database(&conn, table, constraint)?;
        let in_the_code = values(list);
        for value in &in_the_code {
            assert!(
                in_the_database.contains(value),
                "{value} is not in {constraint}"
            );
        }
        for value in &in_the_database {
            assert!(
                in_the_code.contains(value),
                "{value} of {constraint} is not in the code"
            );
        }
        assert_eq!(in_the_code, in_the_database, "{constraint}");
    }
    assert_eq!(THING_KINDS.len(), 13);
    assert_eq!(CABLE_KINDS.len(), 18);
    assert_eq!(STATES.len(), 3);
    Ok(())
}

// every value of the lists goes into the database one by one, and a value that is not in them does not.
#[test]
fn the_database_accepts_each_value_of_the_lists_and_refuses_another() -> TestResult {
    let (_temp, conn) = world()?;
    for (number, entry) in THING_KINDS.iter().enumerate() {
        conn.execute(
            "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', ?1, ?2, ?3, 'ana')",
            (format!("Kind {number}"), format!("kind {number}"), entry.value),
        )?;
    }
    let cable = |from: i64, kind: &str, to: i64, state: &str| {
        conn.execute(
            "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES (?1, ?2, ?3, ?4, 'doc.md', 'x', '2026-12-01', 'pat')",
            (from, kind, to, state),
        )
    };
    for entry in &CABLE_KINDS {
        cable(4, entry.value, 5, "done")?;
    }
    for (entry, kind) in STATES.iter().zip(["uses", "marks", "comes_from"]) {
        cable(11, kind, 12, entry.value)?;
    }
    for (what, refused) in [
        (
            "a kind of thing",
            conn.execute(
                "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'Robot', 'robot', 'robot', 'ana')",
                [],
            ),
        ),
        ("a kind of cable", cable(5, "loves", 4, "trial")),
        ("a state", cable(5, "replaces", 4, "maybe")),
    ] {
        match refused {
            Ok(_) => return Err(format!("{what} went in").into()),
            Err(error) => assert!(error.to_string().contains("is_listed"), "{what}: {error}"),
        }
    }
    Ok(())
}

// each value has a meaning, an example, and a name in lower case with underscores; none is repeated.
#[test]
fn every_value_has_a_meaning_an_example_and_a_plain_name() {
    for (list, count) in [
        (&THING_KINDS[..], 13),
        (&CABLE_KINDS[..], 18),
        (&STATES[..], 3),
    ] {
        assert_eq!(list.len(), count);
        let mut seen = Vec::new();
        for entry in list {
            assert!(!entry.meaning.trim().is_empty(), "{}", entry.value);
            assert!(!entry.example.trim().is_empty(), "{}", entry.value);
            assert!(
                entry.meaning.is_ascii() && entry.example.is_ascii(),
                "{}",
                entry.value
            );
            assert!(
                entry
                    .value
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_'),
                "{}",
                entry.value
            );
            assert!(!seen.contains(&entry.value), "{} is repeated", entry.value);
            seen.push(entry.value);
        }
    }
    for entry in &CABLE_KINDS {
        assert!(
            entry.example.contains(entry.value),
            "the example of {} says the cable",
            entry.value
        );
    }
}

// the seven criteria that tell which kind a thing is, written as a short phrase, fall each in one kind only: the one that
// has the phrase in its meaning.
#[test]
fn each_criterion_of_a_kind_of_thing_falls_in_one_kind_only() {
    let criteria = [
        ("a web page or a screen", "program"),
        ("a code file of the repository", "program"),
        ("a text or data file of the repository", "data"),
        ("a PR", "publication"),
        ("a computer part", "machine"),
        ("a service that is sold", "campaign"),
        ("of conduct", "rule"),
    ];
    for (phrase, kind) in criteria {
        let found: Vec<&str> = THING_KINDS
            .iter()
            .filter(|entry| entry.meaning.contains(phrase))
            .map(|entry| entry.value)
            .collect();
        assert_eq!(found, [kind], "the criterion `{phrase}`");
    }
}
