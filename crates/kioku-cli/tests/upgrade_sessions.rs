//! A house made by the pieces before this one, at schema 12, with tasks held and parked, notes, memories and jots and
//! all their events, is upgraded so that a take can name its session; every event it had stays exactly as it was and
//! the tasks it held behave as before: taken with no session they still count as one active task of the agent.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;

use harness::{Sandbox, TestResult};
use sessions::go;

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
        include_str!("../../kioku-core/src/sql/0011_task_rod.sql"),
        include_str!("../../kioku-core/src/sql/0012_task_move_order.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '12');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana'), ('home-cccc', 'home', 'Mend the roof', 'Rain', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Left it');
         INSERT INTO task_step (task, agent, action) VALUES ('home-bbbb', 'ana', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose word');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before sessions.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before sessions');",
    )?;
    Ok(())
}

// the old events and tasks stay as they were; a task taken before sessions counts as the one of the agent with no
// session and is parked by the next take, a take from a session works, and the new events follow the old ones.
#[test]
fn a_house_of_the_previous_piece_gets_sessions_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 5, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 20\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let column: String = raw.query_row(
        "SELECT group_concat(coalesce(session, '-'), ',') FROM (SELECT session FROM task_step ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(column, "-,-,-");
    let held: String = raw.query_row(
        "SELECT state || ' ' || holder FROM task WHERE id = 'home-bbbb'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(held, "active ana");
    // the task taken before still counts as the one of the agent with no session
    let plain = go(&sandbox, Some("ana"), None, &["take", "home-cccc"])?;
    assert_eq!(plain.code, 0, "{plain:?}");
    assert!(
        plain.stdout.contains("parked home-bbbb: took home-cccc"),
        "{plain:?}"
    );
    let in_session = go(&sandbox, Some("ana"), Some("s1"), &["take", "home-aaaa"])?;
    assert_eq!(in_session.code, 0, "{in_session:?}");
    assert!(
        in_session.stdout.starts_with("taken home-aaaa"),
        "{in_session:?}"
    );
    assert!(
        in_session
            .stdout
            .contains("parked home-cccc: took home-aaaa"),
        "{in_session:?}"
    );
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    let expected = ["parked", "taken", "parked", "taken"];
    let wanted: Vec<String> = expected
        .iter()
        .enumerate()
        .map(|(n, action)| format!("{}{action}", last + 1 + i64::try_from(n).unwrap_or(0)))
        .collect();
    assert_eq!(after, wanted.join(","));
    let sessions: String = raw.query_row(
        "SELECT group_concat(coalesce(session, '-'), ',') FROM (SELECT session FROM task_step ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(sessions, "-,-,-,-,-,-,s1");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
