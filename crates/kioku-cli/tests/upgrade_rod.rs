//! A house made by the previous piece, with tasks, edits, handovers, memories and jots and all their events, is
//! upgraded so that tasks carry a done-when, a stuck mark and the memory they come from; every event it had stays
//! exactly as it was.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

const EVENTS: &str = "SELECT group_concat(id || '|' || at || '|' || agent || '|' || action || '|' || coalesce(memory, '-') || '|' || coalesce(detail, '-') || '|' || coalesce(task, '-') || '|' || coalesce(step, '-') || '|' || coalesce(note, '-'), ';') FROM (SELECT * FROM event ORDER BY id)";

fn house_with_history(sandbox: &Sandbox) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    for sql in [
        include_str!("../../kioku-core/src/sql/0001_base.sql"),
        include_str!("../../kioku-core/src/sql/0002_search.sql"),
        include_str!("../../kioku-core/src/sql/0003_supersede.sql"),
        include_str!("../../kioku-core/src/sql/0004_jots.sql"),
        include_str!("../../kioku-core/src/sql/0005_tasks.sql"),
        include_str!("../../kioku-core/src/sql/0006_task_memories.sql"),
        include_str!("../../kioku-core/src/sql/0007_task_edits.sql"),
        include_str!("../../kioku-core/src/sql/0008_drawer_folders.sql"),
        include_str!("../../kioku-core/src/sql/0009_ideas.sql"),
        include_str!("../../kioku-core/src/sql/0010_pins_and_questions.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '10');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana'), ('home-cccc', 'home', 'Mend the roof', 'Rain', 'ana');
         INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('home-dddd', 'home', 'home-cccc', 'Buy tiles', 'Tiles', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Left it');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose word');
         INSERT INTO task_edit (task, agent, reason, title, why, name) VALUES ('home-aaaa', 'ana', 'A short name', 'Dig the well', 'Water', 'Well');
         INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('home-bbbb', 'ana', 'bo', 'Bo knows oaks');
         INSERT INTO task_step (task, agent, action, result, reason) VALUES ('home-bbbb', 'bo', 'close', 'abandoned', 'Healthy');
         INSERT INTO task_step (task, agent, action, reason) VALUES ('home-bbbb', 'bo', 'reopen', 'Sick after all');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before the rod.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana'), ('home', 'lesson', 'Side note', 'Goes with the newer one.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO link (a, b, agent) VALUES (2, 3, 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before the rod');
         UPDATE jot SET state = 'accepted', reviewed_by = 'ana' WHERE id = 1;",
    )?;
    Ok(())
}

// the tasks keep their text, their edits stay and every event stays as it was; the rules of the house after the
// upgrade work, the events of the old triggers still come in their order, and the new ones follow the old history.
#[test]
fn a_house_of_the_previous_piece_gets_the_rod_the_mark_and_the_memory_and_keeps_its_events()
-> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 10, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 18\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let rows: String = raw.query_row(
        "SELECT group_concat(id || ':' || title || ':' || coalesce(name, '-') || ':' || coalesce(done_when, '-') || ':' || coalesce(stuck, '-') || ':' || coalesce(decision, '-'), ';') FROM (SELECT * FROM task ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(
        rows,
        "home-aaaa:Dig the well:Well:-:-:-;home-bbbb:Fell the oak:-:-:-:-;home-cccc:Mend the roof:-:-:-:-;home-dddd:Buy tiles:-:-:-:-"
    );
    // the old triggers that write events still do, in their order, and the new ones come after the old history
    let opened = sandbox
        .kioku(&["open", "--why", "To see it work", "A task in an old house"])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    raw.execute_batch(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot after the rod');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'decision', 'Fourth', 'Fourth body', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (3, 4, 'ana', 'again');
         INSERT INTO task_edit (task, agent, reason, title, why, name, done_when, decision) VALUES ('home-aaaa', 'ana', 'A rod and a memory', 'Dig the well', 'Water', 'Well', 'Water comes up', 4);
         INSERT INTO task_stuck (task, agent, missing) VALUES ('home-aaaa', 'ana', 'A rope');
         INSERT INTO task_stuck (task, agent) VALUES ('home-aaaa', 'ana');
         INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('home-aaaa', 'ana', 'bo', 'Bo knows wells');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'bo', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'Digging');",
    )?;
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    let expected = [
        "opened",
        "jotted",
        "saved",
        "superseded",
        "edited",
        "stuck",
        "unstuck",
        "handed",
        "taken",
        "noted",
    ];
    let wanted: Vec<String> = expected
        .iter()
        .enumerate()
        .map(|(n, action)| format!("{}{action}", last + 1 + i64::try_from(n).unwrap_or(0)))
        .collect();
    assert_eq!(after, wanted.join(","));
    let state: String = raw.query_row(
        "SELECT done_when || '|' || decision || '|' || coalesce(stuck, '-') || '|' || state || '|' || holder FROM task WHERE id = 'home-aaaa'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(state, "Water comes up|4|-|active|bo");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}

// the pins and the questions of a house of the previous piece stay as they were, and the database goes on writing
// them, in the same order as before, next to the events of the new piece.
#[test]
fn a_house_with_pins_and_questions_keeps_them_and_still_writes_them_in_order() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    sandbox.raw()?.execute_batch(
        "INSERT INTO pin (memory, paper, agent) VALUES (2, 'docs/newer.md', 'ana');
         INSERT INTO event (agent, action, task, detail) VALUES ('ana', 'asked', 'home-cccc', 'quiet for a while: is this task dead? close it or leave a note');",
    )?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 18\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    assert!(kept.contains("|pinned|2|docs/newer.md|"), "{kept}");
    assert!(kept.contains("|asked|-|quiet for a while"), "{kept}");
    raw.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Fifth', 'Fifth body', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (2, 4, 'ana', 'again');
         INSERT INTO task_stuck (task, agent, missing) VALUES ('home-cccc', 'ana', 'Tiles');
         INSERT INTO event (agent, action, task, detail) VALUES ('ana', 'asked', 'home-bbbb', 'quiet for a while: is this task dead? close it or leave a note');",
    )?;
    let after: String = raw.query_row(
        "SELECT group_concat(action || coalesce(memory, ''), ',') FROM (SELECT action, memory FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    assert_eq!(after, "saved4,pinned4,superseded2,stuck,asked");
    let refused = raw
        .execute(
            "INSERT INTO event (agent, action, task, detail) VALUES ('ana', 'asked', 'home-aaaa', 'hello')",
            [],
        )
        .err()
        .map(|error| error.to_string());
    assert!(
        refused.is_some_and(|text| text.contains("written only by kioku idle")),
        "a question with another text is refused"
    );
    Ok(())
}
