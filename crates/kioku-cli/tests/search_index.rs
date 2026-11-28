//! The search index: how it is kept, how a house made before it gets one, and the splitter setting.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, fixture, numbers};
use std::error::Error;
use std::time::{Duration, Instant};

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    Ok(sandbox)
}

// a memory is indexed in the same transaction that writes it, even when it is written without the program.
#[test]
fn a_memory_is_indexed_when_it_is_written_even_without_the_program() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Saved by the program", "uniqueword one")?;
    sandbox.raw()?.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Raw', 'uniqueword two', 'ana')",
    )?;
    let out = sandbox
        .kioku(&["search", "uniqueword"])
        .agent("ana")
        .run()?;
    let mut found = numbers(&out);
    found.sort_unstable();
    assert_eq!(found, [1, 2], "{out:?}");
    Ok(())
}

// a house made before the index existed gets it when the new program opens it, and keeps its memories.
#[test]
fn a_house_made_before_the_index_gets_it_when_it_is_opened() -> TestResult {
    let sandbox = Sandbox::new()?;
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0001_base.sql"))?;
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '1');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0);
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old printer note', 'The printer driver lives in the old house.', 'ana');",
    )?;
    drop(old);
    let before: i64 = sandbox.raw()?.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'memory_fts%'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(before, 0);
    let found = sandbox.kioku(&["search", "printer"]).agent("ana").run()?;
    assert_eq!(found.code, 0, "{found:?}");
    assert_eq!(numbers(&found), [1], "{found:?}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 18\n"), "{doctor:?}");
    sandbox.save(
        "ana",
        "lesson",
        "New printer note",
        "A second printer note.",
    )?;
    let again = sandbox.kioku(&["search", "printer"]).agent("ana").run()?;
    assert_eq!(numbers(&again).len(), 2, "{again:?}");
    let shown = sandbox.kioku(&["admin", "search", "tokenizer"]).run()?;
    assert!(shown.stdout.contains("unicode61"), "{shown:?}");
    Ok(())
}

// the splitter is a setting of the house: the owner reads it and changes it, and the index is rebuilt.
#[test]
fn the_splitter_is_a_setting_of_the_house_that_only_the_owner_changes() -> TestResult {
    let sandbox = ready()?;
    let shown = sandbox.kioku(&["admin", "search", "tokenizer"]).run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    assert!(shown.stdout.contains("unicode61"), "{shown:?}");
    let agent = sandbox
        .kioku(&["admin", "search", "tokenizer", "trigram"])
        .agent("ana")
        .run()?;
    assert_eq!(agent.code, 1, "{agent:?}");
    assert!(agent.stderr.contains("owner"), "{agent:?}");
    let still = sandbox
        .kioku(&["admin", "search", "tokenizer"])
        .agent("pat")
        .run()?;
    assert!(still.stdout.contains("unicode61"), "{still:?}");
    let unknown = sandbox
        .kioku(&["admin", "search", "tokenizer", "klingon"])
        .run()?;
    assert_eq!(unknown.code, 2, "{unknown:?}");
    assert!(unknown.stderr.contains("trigram"), "{unknown:?}");
    let too_many = sandbox
        .kioku(&["admin", "search", "tokenizer", "trigram", "x"])
        .run()?;
    assert_eq!(too_many.code, 2, "{too_many:?}");
    let set = sandbox
        .kioku(&["admin", "search", "tokenizer", "trigram"])
        .agent("pat")
        .run()?;
    assert_eq!(set.code, 0, "{set:?}");
    let now = sandbox.kioku(&["admin", "search", "tokenizer"]).run()?;
    assert!(now.stdout.contains("trigram"), "{now:?}");
    Ok(())
}

// with the default splitter a language without spaces is one long word; with trigrams it is found by pieces,
// and going back to the default keeps every memory searchable.
#[test]
fn trigrams_find_part_of_a_word_and_a_language_without_spaces() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "decision",
        "Other note",
        &fixture("accent_body.txt")?,
    )?;
    sandbox.save(
        "ana",
        "knowledge",
        "Database choice",
        &fixture("cjk_body.txt")?,
    )?;
    let cjk = fixture("cjk_query.txt")?;
    let found = |word: &str| -> Result<Vec<i64>, Box<dyn Error>> {
        Ok(numbers(
            &sandbox.kioku(&["search", "--", word]).agent("ana").run()?,
        ))
    };
    assert!(found("cami")?.is_empty());
    assert!(found(&cjk)?.is_empty());
    let set = sandbox
        .kioku(&["admin", "search", "tokenizer", "trigram"])
        .run()?;
    assert_eq!(set.code, 0, "{set:?}");
    assert_eq!(found("cami")?, [1]);
    assert_eq!(found(&cjk)?, [2]);
    assert_eq!(found("CAMION")?, [1]);
    assert!(
        found("ca")?.is_empty(),
        "less than three letters match nothing"
    );
    sandbox.save(
        "ana",
        "lesson",
        "Saved with trigrams",
        "another carrot note",
    )?;
    assert_eq!(found("rrot")?, [3]);
    let back = sandbox
        .kioku(&["admin", "search", "tokenizer", "unicode61"])
        .run()?;
    assert_eq!(back.code, 0, "{back:?}");
    assert!(found("cami")?.is_empty());
    assert_eq!(found("camion")?, [1]);
    assert_eq!(found("carrot")?, [3]);
    let count: i64 = sandbox
        .raw()?
        .query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?;
    assert_eq!(count, 3);
    Ok(())
}

// after the splitter changes the index agrees with the memories, whatever was saved before and after.
#[test]
fn changing_the_splitter_leaves_the_index_in_step_with_the_memories() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "First", "alpha")?;
    sandbox
        .kioku(&["admin", "search", "tokenizer", "trigram"])
        .run()?;
    sandbox.save("ana", "lesson", "Second", "alpha beta")?;
    let raw = sandbox.raw()?;
    raw.execute_batch("INSERT INTO memory_fts (memory_fts, rank) VALUES ('integrity-check', 1)")?;
    let tables: i64 = raw.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE name = 'memory_fts'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(tables, 1);
    Ok(())
}

// with some thousands of memories a search still answers in well under a second.
#[test]
fn some_thousands_of_memories_are_searched_in_under_a_second() -> TestResult {
    let sandbox = ready()?;
    {
        let mut raw = sandbox.raw()?;
        let tx = raw.transaction()?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', ?1, ?2, 'ana')",
            )?;
            for n in 0..5_000_u32 {
                let title = format!("Memory {n} about topic{}", n % 50);
                let body = (0..40)
                    .map(|k| format!("word{}", (n.wrapping_mul(31).wrapping_add(k * 7)) % 700))
                    .collect::<Vec<_>>()
                    .join(" ");
                insert.execute((&title, &body))?;
            }
        }
        tx.commit()?;
    }
    let started = Instant::now();
    let out = sandbox
        .kioku(&["search", "--all", "topic7", "word12", "word345", "nothing"])
        .agent("ana")
        .run()?;
    let took = started.elapsed();
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(numbers(&out).len(), 5, "{out:?}");
    assert!(out.stdout.contains(" more"), "{out:?}");
    assert!(took < Duration::from_secs(1), "the search took {took:?}");
    Ok(())
}
