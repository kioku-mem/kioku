//! What the database refuses and records by itself about the memories and jots that live in a task, and about the
//! index of the words of tasks.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, finish, park, ready, refused, scalar, step, task};

fn memory(drawer: &str, title: &str, task: Option<&str>) -> String {
    let task = task.map_or("NULL".to_owned(), |id| format!("'{id}'"));
    format!(
        "INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('{drawer}', 'lesson', '{title}', 'A body for {title}', 'ana', {task})"
    )
}

fn jot(drawer: &str, text: &str, task: Option<&str>) -> String {
    let task = task.map_or("NULL".to_owned(), |id| format!("'{id}'"));
    format!(
        "INSERT INTO jot (drawer, author, text, task) VALUES ('{drawer}', 'wil', '{text}', {task})"
    )
}

// a memory names a task that exists and lives in the drawer of that task, in every drawer; a loose memory still
// names none.
#[test]
fn a_memory_names_a_task_that_exists_in_its_own_drawer() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Paint the fence", "ana"))?;
    conn.execute_batch(&task("app-bbbb", "Tune the engine", "ana"))?;
    conn.execute_batch(&task("personal-cccc", "A private chore", "kai"))?;
    refused(
        &conn,
        &memory("home", "Nowhere", Some("home-zzzz")),
        "unknown task",
    );
    refused(
        &conn,
        &memory("app", "Wrong drawer", Some("home-aaaa")),
        "drawer of its task",
    );
    refused(
        &conn,
        &memory("home", "Wrong drawer too", Some("app-bbbb")),
        "drawer of its task",
    );
    refused(
        &conn,
        &memory("home", "Not the personal one", Some("personal-cccc")),
        "drawer of its task",
    );
    conn.execute_batch(&memory("home", "Primer", Some("home-aaaa")))?;
    conn.execute_batch(&memory("app", "Plugs", Some("app-bbbb")))?;
    conn.execute_batch(&memory("personal", "Private", Some("personal-cccc")))?;
    conn.execute_batch(&memory("home", "Loose", None))?;
    let tasks = scalar(
        &conn,
        "SELECT group_concat(coalesce(task, '-'), ',') FROM (SELECT task FROM memory WHERE title <> 'First title' ORDER BY id)",
    )?;
    assert_eq!(tasks, "home-aaaa,app-bbbb,personal-cccc,-");
    let saved = scalar(
        &conn,
        "SELECT count(*) FROM event WHERE action = 'saved' AND memory > 1",
    )?;
    assert_eq!(saved, "4");
    Ok(())
}

// the task of a memory never changes, not to another task, not to none, not from none; the rule that keeps a
// memory whole still refuses the rest, and replacing a memory of a task still works.
#[test]
fn the_task_of_a_memory_never_changes() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Paint the fence", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    conn.execute_batch(&memory("home", "In a task", Some("home-aaaa")))?;
    conn.execute_batch(&memory("home", "Loose", None))?;
    let fixed = "the task of a memory cannot change";
    refused(&conn, "UPDATE memory SET task = NULL WHERE id = 2", fixed);
    refused(
        &conn,
        "UPDATE memory SET task = 'home-bbbb' WHERE id = 2",
        fixed,
    );
    refused(
        &conn,
        "UPDATE memory SET task = 'home-aaaa' WHERE id = 3",
        fixed,
    );
    refused(
        &conn,
        "UPDATE memory SET task = 'home-bbbb', title = 'Other' WHERE id = 2",
        "memory cannot",
    );
    refused(
        &conn,
        "UPDATE memory SET title = 'Other' WHERE id = 2",
        "a memory cannot be changed",
    );
    conn.execute_batch(&memory("home", "A better one", Some("home-aaaa")))?;
    conn.execute_batch(
        "INSERT INTO supersession (old, new, agent, reason) VALUES (2, 4, 'ana', 'Better')",
    )?;
    let state = scalar(
        &conn,
        "SELECT state || '|' || task FROM memory WHERE id = 2",
    )?;
    assert_eq!(state, "superseded|home-aaaa");
    Ok(())
}

// a jot names a task that exists and lives in the drawer of that task, and never changes it.
#[test]
fn a_jot_names_a_task_in_its_own_drawer_and_keeps_it() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Paint the fence", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    conn.execute_batch(&task("app-cccc", "Tune the engine", "ana"))?;
    refused(
        &conn,
        &jot("home", "Nowhere", Some("home-zzzz")),
        "unknown task",
    );
    refused(
        &conn,
        &jot("app", "Wrong drawer", Some("home-aaaa")),
        "drawer of its task",
    );
    refused(
        &conn,
        &jot("home", "Wrong drawer too", Some("app-cccc")),
        "drawer of its task",
    );
    conn.execute_batch(&jot("home", "In a task", Some("home-aaaa")))?;
    conn.execute_batch(&jot("home", "Loose", None))?;
    let fixed = "the task of a jot cannot change";
    refused(&conn, "UPDATE jot SET task = NULL WHERE id = 1", fixed);
    refused(
        &conn,
        "UPDATE jot SET task = 'home-bbbb' WHERE id = 1",
        fixed,
    );
    refused(
        &conn,
        "UPDATE jot SET task = 'home-aaaa' WHERE id = 2",
        fixed,
    );
    conn.execute_batch("UPDATE jot SET state = 'accepted', reviewed_by = 'ana' WHERE id = 1")?;
    let kept = scalar(&conn, "SELECT state || '|' || task FROM jot WHERE id = 1")?;
    assert_eq!(kept, "accepted|home-aaaa");
    Ok(())
}

fn found(conn: &rusqlite::Connection, word: &str) -> Result<String, Box<dyn std::error::Error>> {
    scalar(
        conn,
        &format!(
            "SELECT coalesce(group_concat(task, ','), '-') FROM (SELECT task FROM task_fts WHERE task_fts MATCH '\"{word}\"' ORDER BY task)"
        ),
    )
}

// the words of a task are indexed the moment it is opened and each note is added the moment it is written, the
// parking one too; a task keeps one row; a closed task is still found.
#[test]
fn the_words_of_a_task_are_indexed_when_it_is_opened_and_noted() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Paint the fence', 'The quartz stain shows', 'ana')",
    )?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    assert_eq!(found(&conn, "fence")?, "home-aaaa");
    assert_eq!(found(&conn, "quartz")?, "home-aaaa");
    assert_eq!(found(&conn, "roof")?, "home-bbbb");
    assert_eq!(found(&conn, "needed")?, "home-bbbb");
    assert_eq!(found(&conn, "lantern")?, "-");
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'The lantern is in the shed')",
    )?;
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'The ladder is borrowed')",
    )?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&park("home-bbbb", "ana", "Waiting for the tiles"))?;
    assert_eq!(found(&conn, "lantern")?, "home-aaaa");
    assert_eq!(found(&conn, "ladder")?, "home-aaaa");
    assert_eq!(found(&conn, "tiles")?, "home-bbbb");
    assert_eq!(found(&conn, "fence")?, "home-aaaa");
    let rows = scalar(&conn, "SELECT count(*) FROM task_fts")?;
    assert_eq!(rows, "2");
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&finish("home-bbbb", "ana", "Done"))?;
    assert_eq!(found(&conn, "roof")?, "home-bbbb");
    assert_eq!(found(&conn, "tiles")?, "home-bbbb");
    Ok(())
}
