//! The help of `kioku wire`: shown when the number is missing, with the lists of the cable kinds, the states and the thing kinds
//! that the database checks accept, in the same order and with each value once, and with what the people who tried the first
//! version learned. The lists are read here from the checks of the tables in `sqlite_schema`, not from the code.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use rusqlite::Connection;
use wiring::Map;

type Failure = Box<dyn std::error::Error>;

/// The values that the check named `constraint` of `table` lists, as the database has them.
fn listed_in_the_database(
    conn: &Connection,
    table: &str,
    constraint: &str,
) -> Result<Vec<String>, Failure> {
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

fn the_help(map: &Map) -> Result<String, Failure> {
    let out = map.sandbox.kioku(&["wire"]).run()?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    Ok(out.stderr)
}

// the lines under a heading that is alone on its line, up to the first line that is not indented.
fn section<'a>(help: &'a str, heading: &str) -> Vec<&'a str> {
    assert_eq!(
        help.lines().filter(|line| *line == heading).count(),
        1,
        "{heading} must be alone on one line, once"
    );
    help.lines()
        .skip_while(|line| *line != heading)
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .collect()
}

fn value_of(line: &str) -> &str {
    line.strip_prefix("  ")
        .and_then(|rest| rest.split(':').next())
        .unwrap_or("")
}

// the three sections of the help list the values of the checks of the database: every one of them, no other, once each and in the
// same order.
#[test]
fn the_sections_of_the_help_are_the_lists_of_the_checks_of_the_database() -> TestResult {
    let map = Map::new()?;
    let conn = map.sandbox.raw()?;
    let help = the_help(&map)?;
    for (heading, table, constraint) in [
        ("Cable kinds:", "cable", "cable_kind_is_listed"),
        ("States:", "cable", "cable_state_is_listed"),
        ("Thing kinds:", "thing", "thing_kind_is_listed"),
    ] {
        let in_the_database = listed_in_the_database(&conn, table, constraint)?;
        let lines = section(&help, heading);
        let in_the_help: Vec<String> = lines.iter().map(|line| value_of(line).to_owned()).collect();
        for value in &in_the_database {
            assert!(
                in_the_help.contains(value),
                "{value} of {constraint} is not in {heading}"
            );
        }
        for value in &in_the_help {
            assert!(
                in_the_database.contains(value),
                "{value} of {heading} is not in {constraint}"
            );
        }
        assert_eq!(in_the_help, in_the_database, "{heading}");
        for line in lines {
            assert!(line.starts_with("  "), "{line:?}");
            let (value, rest) = line
                .trim_start()
                .split_once(": ")
                .ok_or("a value has its meaning after a colon")?;
            let meaning = rest.split(" (for example").next().unwrap_or("");
            assert!(
                meaning.chars().filter(|c| c.is_alphabetic()).count() >= 12,
                "{value}: {meaning:?}"
            );
            assert!(rest.contains("(for example: "), "{value}: no example");
        }
    }
    Ok(())
}

// the example of each kind of cable is written as a cable is: from, the kind between bars, to; and the others have one too.
#[test]
fn the_example_of_each_kind_of_cable_is_written_as_a_cable_is() -> TestResult {
    let map = Map::new()?;
    let help = the_help(&map)?;
    for line in section(&help, "Cable kinds:") {
        let value = value_of(line);
        let example = line
            .split("(for example: ")
            .nth(1)
            .and_then(|rest| rest.strip_suffix(')'))
            .ok_or("an example closes the line")?;
        let parts: Vec<&str> = example.split(" | ").collect();
        assert_eq!(parts.len(), 3, "{line:?}");
        assert_eq!(parts.get(1).copied(), Some(value), "{line:?}");
        assert!(parts.iter().all(|part| !part.trim().is_empty()), "{line:?}");
    }
    Ok(())
}

// the start is the line of use with the five options, and the text that follows says what each is for and what the first version
// taught, outside the lists.
#[test]
fn the_help_says_how_to_use_it_and_what_the_first_version_taught() -> TestResult {
    let map = Map::new()?;
    let help = the_help(&map)?;
    let first = help.lines().next().ok_or("an empty help")?;
    assert!(
        first.starts_with("kioku: usage: kioku wire <number>"),
        "{first:?}"
    );
    for option in ["--thing", "--cable", "--retire", "--alias", "--here"] {
        assert!(first.contains(option), "{option} is not in the line of use");
    }
    let outside = help
        .split("Cable kinds:")
        .next()
        .ok_or("the help has no lists")?;
    let text = outside.lines().skip(1).collect::<Vec<_>>().join("\n");
    for option in ["--thing", "--alias", "--retire"] {
        assert!(
            text.contains(option),
            "{option} is not explained after the line of use"
        );
    }
    for word in [
        "second phrase",
        "whole word",
        "again",
        "idea",
        "owner",
        "whole memory",
        "done_by",
        "notifies_via",
        "version",
        "talks about",
        "never creates",
        "@<drawer>",
        "home",
        "personal",
    ] {
        assert!(
            text.contains(word),
            "{word:?} is not in the help outside the lists"
        );
    }
    assert!(
        text.lines()
            .any(|line| line.contains("create") && line.contains("name")),
        "no line says when a thing is created"
    );
    Ok(())
}

// the help is the same whether or not someone says who they are, writes nothing and leaves no trace, and it is not the answer of
// a number that is missing in another command.
#[test]
fn the_help_needs_no_caller_and_writes_nothing() -> TestResult {
    let map = Map::new()?;
    let before = map.everything()?;
    let anonymous = the_help(&map)?;
    let named = map.sandbox.kioku(&["wire"]).agent("bo").run()?;
    assert_eq!(named.code, 2, "{named:?}");
    assert_eq!(named.stderr, anonymous);
    assert_eq!(map.everything()?, before);
    assert!(!anonymous.chars().any(|c| c.is_control() && c != '\n'));
    assert!(anonymous.is_ascii());
    Ok(())
}

// the help names `--new` in its first line, and says in a sentence that, before a thing with a kind is made, the similar things of the
// drawer of the memory and of `home` are looked at, that the order stops with code 4 and writes nothing when there is one, and that
// `--new` makes it anyway.
#[test]
fn the_help_says_the_stop_and_new() -> TestResult {
    let map = Map::new()?;
    let help = the_help(&map)?;
    let first = help.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("kioku: usage: kioku wire <number> "),
        "{first}"
    );
    assert!(first.contains("--new"), "{first}");
    assert!(first.contains("--here"), "{first}");
    for word in ["--new", "--here", "similar", "code 4"] {
        assert!(help.contains(word), "{word}");
    }
    let sentence = help
        .lines()
        .find(|line| line.contains("similar"))
        .ok_or("no line with similar")?;
    assert!(sentence.contains("home"), "{sentence}");
    assert!(sentence.contains("code 4"), "{sentence}");
    assert!(sentence.contains("writes nothing"), "{sentence}");
    assert!(sentence.contains("--new"), "{sentence}");
    Ok(())
}

// the help says how a memory denies a cable that another memory said: the form with a phrase on one line, what it retires and
// who denies it in the same sentence, and that it takes no state.
#[test]
fn the_help_says_how_a_memory_denies_a_cable_of_another_memory() -> TestResult {
    let map = Map::new()?;
    let help = the_help(&map)?.to_lowercase();
    assert!(
        help.lines()
            .any(|line| line.contains("--retire") && line.contains("<phrase>")),
        "no line has --retire and <phrase>"
    );
    assert!(
        help.split(['.', ':'])
            .any(|sentence| sentence.contains("another memory") && sentence.contains("denies")),
        "no sentence has another memory and denies"
    );
    assert!(help.contains("takes no state"), "it does not say the state");
    assert!(
        help.contains("without a phrase it retires only the cables of this memory"),
        "it does not say what a retirement with no phrase retires"
    );
    Ok(())
}
