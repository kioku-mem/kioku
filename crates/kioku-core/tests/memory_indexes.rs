//! The indexes of the memories: one for each state, so that what no longer counts does not weigh on what does.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::search::{Scope, Search};
use kioku_core::{Store, Tokenizer};
use rusqlite::Connection;
use std::error::Error;

const INDEXES: [(&str, &str); 3] = [
    ("memory_fts", "current"),
    ("memory_superseded_fts", "superseded"),
    ("memory_archived_fts", "archived"),
];

fn remember(conn: &Connection, title: &str) -> Result<i64, Box<dyn Error>> {
    conn.execute(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', ?1, 'some body', 'ana')",
        [title],
    )?;
    Ok(conn.last_insert_rowid())
}

fn replace(conn: &Connection, old: i64, new: i64) -> TestResult {
    conn.execute(
        "INSERT INTO supersession (old, new, agent, reason) VALUES (?1, ?2, 'ana', 'it changed')",
        [old, new],
    )?;
    Ok(())
}

/// The numbers that each index finds for a word, checking that every index agrees with its memories.
fn found(conn: &Connection, word: &str) -> Result<[Vec<i64>; 3], Box<dyn Error>> {
    let mut all = [Vec::new(), Vec::new(), Vec::new()];
    for ((index, _), rows) in INDEXES.iter().zip(&mut all) {
        conn.execute_batch(&format!(
            "INSERT INTO {index} ({index}, rank) VALUES ('integrity-check', 1)"
        ))?;
        *rows = conn
            .prepare(&format!(
                "SELECT rowid FROM {index} WHERE {index} MATCH ?1 ORDER BY rowid"
            ))?
            .query_map([word], |row| row.get(0))?
            .collect::<Result<Vec<i64>, _>>()?;
    }
    Ok(all)
}

// a memory is in the index of its state and in no other one, and it changes of index when its state changes.
#[test]
fn a_memory_is_only_in_the_index_of_its_state() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    for tokenizer in Tokenizer::ALL {
        store.set_search_tokenizer(tokenizer)?;
        let conn = temp.raw()?;
        let word = format!("{}word", tokenizer.as_str());
        let old = remember(&conn, &word)?;
        let new = remember(&conn, &word)?;
        let cold = remember(&conn, &word)?;
        assert_eq!(found(&conn, &word)?, [vec![old, new, cold], vec![], vec![]]);
        replace(&conn, old, new)?;
        assert_eq!(found(&conn, &word)?, [vec![new, cold], vec![old], vec![]]);
        let rule: String = conn.query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'memory_keep'",
            [],
            |row| row.get(0),
        )?;
        conn.execute_batch("DROP TRIGGER memory_keep")?;
        conn.execute("UPDATE memory SET state = 'archived' WHERE id = ?1", [cold])?;
        conn.execute_batch(&rule)?;
        assert_eq!(found(&conn, &word)?, [vec![new], vec![old], vec![cold]]);
    }
    Ok(())
}

// changing the splitter makes the three indexes again with the new one and counts every memory.
#[test]
fn the_splitter_is_the_same_in_the_three_indexes() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    let conn = temp.raw()?;
    let new = remember(&conn, "partition")?;
    replace(&conn, 1, new)?;
    for (tokenizer, pieces) in [(Tokenizer::Trigram, 1), (Tokenizer::Unicode61, 0)] {
        assert_eq!(store.set_search_tokenizer(tokenizer)?, 2);
        assert_eq!(found(&conn, "irs")?[1].len(), pieces);
        for (index, state) in INDEXES {
            let sql: String = conn.query_row(
                "SELECT sql FROM sqlite_schema WHERE name = ?1",
                [index],
                |row| row.get(0),
            )?;
            assert!(sql.contains(tokenizer.as_str()), "{sql}");
            assert!(sql.contains(&format!("memory_{state}")), "{sql}");
        }
    }
    Ok(())
}

// the views that feed the indexes are read with a schema that is not trusted, as every connection of the program does.
#[test]
fn the_indexes_are_rebuilt_and_checked_with_a_schema_that_is_not_trusted() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let conn = temp.raw()?;
    conn.pragma_update(None, "trusted_schema", false)?;
    let new = remember(&conn, "second")?;
    replace(&conn, 1, new)?;
    for (index, _) in INDEXES {
        conn.execute_batch(&format!("INSERT INTO {index} ({index}) VALUES ('rebuild')"))?;
    }
    assert_eq!(found(&conn, "first")?, [vec![], vec![1], vec![]]);
    assert_eq!(found(&conn, "second")?, [vec![new], vec![], vec![]]);
    Ok(())
}

fn order(store: &Store, text: &str) -> Result<Vec<i64>, Box<dyn Error>> {
    let terms = kioku_core::search::terms(&[text.to_owned()]).words;
    Ok(store
        .search(
            "ana",
            &Search {
                terms: &terms,
                scope: Scope::Drawer("home"),
                task: None,
                limit: 10,
                archived: false,
            },
        )?
        .hits
        .iter()
        .map(|hit| hit.id)
        .collect())
}

// thirty replaced memories that repeat a word do not make that word common among the memories that count.
#[test]
fn what_was_replaced_does_not_weigh_on_the_order_of_what_counts() -> TestResult {
    let temp = Temp::new()?;
    let store = temp.house()?;
    let conn = temp.raw()?;
    let rare = remember(&conn, "harbor crane")?;
    let common = remember(&conn, "lantern crane crane")?;
    for n in 0..6 {
        remember(&conn, &format!("lantern {n}"))?;
    }
    let words = "harbor lantern";
    let before = order(&store, words)?;
    assert_eq!(before.first(), Some(&rare));
    assert!(before.contains(&common));
    let mut old = remember(&conn, "harbor draft")?;
    for n in 0..30 {
        let new = remember(&conn, &format!("harbor draft {n}"))?;
        replace(&conn, old, new)?;
        old = new;
    }
    let last = remember(&conn, "finished")?;
    replace(&conn, old, last)?;
    let after = order(&store, words)?;
    assert_eq!(after.get(..before.len()), Some(before.as_slice()));
    Ok(())
}
