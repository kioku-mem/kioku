//! The search index of the library: the splitter setting and the guard that surrounds its change.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::search::{Scope, Search};
use kioku_core::{Options, Store, Tokenizer};
use std::time::Duration;

fn words(text: &str) -> Vec<String> {
    kioku_core::search::terms(&[text.to_owned()]).words
}

fn found(store: &Store, text: &str) -> Result<usize, Box<dyn std::error::Error>> {
    let terms = words(text);
    let answer = store.search(
        "ana",
        &Search {
            terms: &terms,
            scope: Scope::Drawer("home"),
            task: None,
            limit: 5,
            archived: false,
        },
    )?;
    Ok(answer.hits.len())
}

// the splitter is read back, changed, and the index follows it.
#[test]
fn the_splitter_is_stored_and_the_index_follows_it() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    assert_eq!(store.search_tokenizer()?, Tokenizer::Unicode61);
    assert_eq!(found(&store, "first")?, 1);
    assert_eq!(found(&store, "irs")?, 0);
    assert_eq!(store.set_search_tokenizer(Tokenizer::Trigram)?, 1);
    assert_eq!(store.search_tokenizer()?, Tokenizer::Trigram);
    assert_eq!(found(&store, "irs")?, 1);
    assert_eq!(store.set_search_tokenizer(Tokenizer::Unicode61)?, 1);
    assert_eq!(found(&store, "irs")?, 0);
    assert_eq!(found(&store, "first")?, 1);
    Ok(())
}

// the structure guard of the connection comes back after the splitter changes.
#[test]
fn the_structure_guard_is_back_after_the_splitter_changes() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.set_search_tokenizer(Tokenizer::Trigram)?;
    for sql in [
        "CREATE TABLE extra (x TEXT)",
        "DROP TABLE memory_fts",
        "DROP TRIGGER memory_index",
        "CREATE VIRTUAL TABLE extra_fts USING fts5(a)",
    ] {
        assert!(
            store.connection().execute_batch(sql).is_err(),
            "accepted: {sql}"
        );
    }
    Ok(())
}

// when the rebuild cannot start, the old index stays and the guard is back.
#[test]
fn a_rebuild_that_fails_keeps_the_old_index_and_the_guard() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let options = Options {
        busy_timeout: Duration::from_millis(100),
        ..Options::default()
    };
    let mut store = Store::open_with(temp.path(), options)?;
    let other = temp.raw()?;
    other.execute_batch("BEGIN IMMEDIATE")?;
    assert!(store.set_search_tokenizer(Tokenizer::Trigram).is_err());
    other.execute_batch("ROLLBACK")?;
    assert_eq!(store.search_tokenizer()?, Tokenizer::Unicode61);
    assert_eq!(found(&store, "first")?, 1);
    assert!(
        store
            .connection()
            .execute_batch("DROP TABLE memory_fts")
            .is_err()
    );
    Ok(())
}

// each memory has exactly one entry in the index, and the trigger that makes it is the one that does.
#[test]
fn every_memory_has_its_entry_in_the_index() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;
    conn.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Second', 'beta', 'ana')",
    )?;
    conn.execute_batch("INSERT INTO memory_fts (memory_fts, rank) VALUES ('integrity-check', 1)")?;
    let hits: i64 = conn.query_row(
        "SELECT count(*) FROM memory_fts WHERE memory_fts MATCH 'beta'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(hits, 1);
    Ok(())
}
