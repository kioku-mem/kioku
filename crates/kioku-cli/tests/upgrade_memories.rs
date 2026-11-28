//! A house made by the previous piece, with tasks, notes, memories and jots, is upgraded so that memories and jots
//! can live in a task and the words of the tasks are searched; nothing it held is lost.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

fn house_with_tasks(sandbox: &Sandbox, splitter: &str) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0001_base.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0002_search.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0003_supersede.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0004_jots.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0005_tasks.sql"))?;
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(&format!(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '5');
         UPDATE meta SET value = '{splitter}' WHERE key = 'search_tokenizer';
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Sigma fence', 'The quartz stain shows', 'ana'), ('home-bbbb', 'home', 'Mend the roof', 'Rain gets in', 'ana');
         INSERT INTO task_note (task, author, text) VALUES ('home-bbbb', 'ana', 'The lantern is in the shed'), ('home-bbbb', 'ana', 'The ladder is borrowed');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before memories lived in tasks.', 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before tasks held jots');"
    ))?;
    if splitter == "trigram" {
        old.execute_batch(
            "DROP TABLE memory_fts;
             CREATE VIRTUAL TABLE memory_fts USING fts5(title, body, content = 'memory', content_rowid = 'id', tokenize = 'trigram remove_diacritics 1');
             INSERT INTO memory_fts (memory_fts) VALUES ('rebuild');
             DROP TABLE jot_fts;
             CREATE VIRTUAL TABLE jot_fts USING fts5(text, content = 'jot', content_rowid = 'id', tokenize = 'trigram remove_diacritics 1');
             INSERT INTO jot_fts (jot_fts) VALUES ('rebuild');",
        )?;
    }
    Ok(())
}

fn found(sandbox: &Sandbox, word: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT coalesce(group_concat(task, ','), '-') FROM (SELECT task FROM task_fts WHERE task_fts MATCH ?1 ORDER BY task)",
        [format!("\"{word}\"")],
        |row| row.get(0),
    )?)
}

// the upgrade keeps the tasks, the notes, the memories and the jots, indexes the words of the tasks that already
// exist, and the new rules work in the upgraded house.
#[test]
fn a_house_of_the_previous_piece_gets_memories_in_tasks_and_keeps_what_it_held() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_tasks(&sandbox, "unicode61")?;
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 14\n"), "{doctor:?}");
    assert_eq!(found(&sandbox, "quartz")?, "home-aaaa");
    assert_eq!(found(&sandbox, "ladder")?, "home-bbbb");
    assert_eq!(found(&sandbox, "roof")?, "home-bbbb");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(
        "SELECT (SELECT count(*) FROM memory) || (SELECT count(*) FROM jot) || (SELECT count(*) FROM task) || (SELECT count(*) FROM task_note)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(kept, "1122");
    let jotted = sandbox
        .kioku(&["jot", "--task", "home-aaaa", "A jot in an old house"])
        .agent("wil")
        .run()?;
    assert_eq!(jotted.code, 0, "{jotted:?}");
    let saved = sandbox
        .kioku(&[
            "save",
            "--task",
            "home-bbbb",
            "--kind",
            "lesson",
            "Tiles",
            "Slate tiles",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}

// a house that already searches by pieces of three letters gets its task index made the same way.
#[test]
fn the_index_of_tasks_follows_the_splitter_of_the_house_it_upgrades() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_tasks(&sandbox, "trigram")?;
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 14\n"), "{doctor:?}");
    let sql: String = sandbox.raw()?.query_row(
        "SELECT sql FROM sqlite_schema WHERE name = 'task_fts'",
        [],
        |row| row.get(0),
    )?;
    assert!(sql.contains("trigram"), "{sql}");
    assert_eq!(found(&sandbox, "igma")?, "home-aaaa");
    assert_eq!(found(&sandbox, "ladder")?, "home-bbbb");
    Ok(())
}
