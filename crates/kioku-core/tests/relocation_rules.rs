//! What the database refuses and records by itself when a tree of tasks changes drawer, written to without going
//! through the program.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use rusqlite::Connection;
use tasks::{TestResult, child, park, ready, refused, scalar, step, task};

/// The house of `ready` with the drawer `dos`, the tasks `app-aaaa` (with the child `app-bbbb`) and `app-cccc`, a
/// memory and a jot in the first one, and a loose memory and a loose jot of the drawer.
fn house() -> Result<(house::Temp, Connection), Box<dyn std::error::Error>> {
    let (temp, conn) = ready()?;
    conn.execute_batch(
        "INSERT INTO drawer (id, name, class, path) VALUES ('dos', 'Dos', 'repo', 'projects/dos')",
    )?;
    conn.execute_batch(&task("app-aaaa", "Build the shed", "ana"))?;
    conn.execute_batch(&child("app-bbbb", "app-aaaa", "Pour the base", "ana"))?;
    conn.execute_batch(&task("app-cccc", "Sweep the yard", "ana"))?;
    conn.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('app', 'lesson', 'Shed footing', 'Quartz sand.', 'ana', 'app-aaaa');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('app', 'lesson', 'Loose note', 'Nothing here.', 'ana');
         INSERT INTO jot (drawer, author, text, task) VALUES ('app', 'wil', 'A jot of the shed', 'app-aaaa');
         INSERT INTO jot (drawer, author, text) VALUES ('app', 'wil', 'A loose jot');",
    )?;
    Ok((temp, conn))
}

fn memory_of_the_shed(conn: &Connection) -> Result<String, Box<dyn std::error::Error>> {
    scalar(conn, "SELECT id FROM memory WHERE task = 'app-aaaa'")
}

fn jot_of_the_shed(conn: &Connection) -> Result<String, Box<dyn std::error::Error>> {
    scalar(conn, "SELECT id FROM jot WHERE task = 'app-aaaa'")
}

fn relocation(task: &str, agent: &str, to: &str) -> String {
    format!("INSERT INTO relocation (task, agent, to_drawer) VALUES ('{task}', '{agent}', '{to}')")
}

fn row(relocation: i64, kind: &str, item: &str, from: &str, to: &str) -> String {
    format!(
        "INSERT INTO relocation_row (relocation, kind, item, from_drawer, to_drawer) VALUES ({relocation}, '{kind}', '{item}', '{from}', '{to}')"
    )
}

/// Relocates the shed, its child, its memory and its jot to `dos`, as the program does.
fn relocate_the_shed(conn: &Connection) -> TestResult {
    let memory = memory_of_the_shed(conn)?;
    let jot = jot_of_the_shed(conn)?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    conn.execute_batch(&row(1, "task", "app-aaaa", "app", "dos"))?;
    conn.execute_batch(&row(1, "task", "app-bbbb", "app", "dos"))?;
    conn.execute_batch(&row(1, "memory", &memory, "app", "dos"))?;
    conn.execute_batch(&row(1, "jot", &jot, "app", "dos"))?;
    Ok(())
}

// only the owner writes a relocation; the message says so.
#[test]
fn only_the_owner_writes_a_relocation() -> TestResult {
    let (_temp, conn) = house()?;
    for agent in ["ana", "bo", "wil", "kai"] {
        refused(&conn, &relocation("app-aaaa", agent, "dos"), "owner");
    }
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation")?, "0");
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation")?, "1");
    Ok(())
}

// a relocation goes to another drawer, never to the personal one, and never starts from it.
#[test]
fn a_relocation_goes_to_another_drawer_and_does_not_touch_the_personal_one() -> TestResult {
    let (_temp, conn) = house()?;
    refused(
        &conn,
        &relocation("app-aaaa", "pat", "app"),
        "already lives in that drawer",
    );
    refused(
        &conn,
        &relocation("app-aaaa", "pat", "personal"),
        "personal",
    );
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('personal-aaaa', 'personal', 'Private chore', 'x', 'pat')",
    )?;
    refused(
        &conn,
        &relocation("personal-aaaa", "pat", "dos"),
        "personal",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation")?, "0");
    Ok(())
}

// an idea and the parent of the ideas are not relocated.
#[test]
fn an_idea_is_not_relocated() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by, idea) VALUES ('app-iiii', 'app', 'Ideas', 'The parent', 'ana', 2);
         INSERT INTO task (id, drawer, parent, title, why, created_by, idea) VALUES ('app-jjjj', 'app', 'app-iiii', 'Paint it green', 'A thought', 'ana', 1);",
    )?;
    refused(&conn, &relocation("app-iiii", "pat", "dos"), "idea");
    refused(&conn, &relocation("app-jjjj", "pat", "dos"), "idea");
    Ok(())
}

// the rows of a relocation are applied by the database: the tasks, the memory and the jot change drawer, nothing
// else changes, and the history of the first task says so.
#[test]
fn the_rows_of_a_relocation_are_applied_and_the_history_says_so() -> TestResult {
    let (_temp, conn) = house()?;
    relocate_the_shed(&conn)?;
    let moved = scalar(
        &conn,
        "SELECT group_concat(id || ':' || drawer, ' ') FROM (SELECT id, drawer FROM task ORDER BY id)",
    )?;
    assert_eq!(moved, "app-aaaa:dos app-bbbb:dos app-cccc:app");
    let memories = scalar(
        &conn,
        "SELECT group_concat(drawer, ' ') FROM (SELECT drawer FROM memory ORDER BY id)",
    )?;
    assert_eq!(memories, "home dos app");
    let jots = scalar(
        &conn,
        "SELECT group_concat(drawer, ' ') FROM (SELECT drawer FROM jot ORDER BY id)",
    )?;
    assert_eq!(jots, "dos app");
    let event = scalar(
        &conn,
        "SELECT agent || '|' || task || '|' || detail FROM event WHERE action = 'relocated'",
    )?;
    assert_eq!(event, "pat|app-aaaa|from app to dos | relocation #1");
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation_row")?, "4");
    Ok(())
}

// the return of a relocation is another relocation, and its history line says which one it undoes.
#[test]
fn the_return_of_a_relocation_is_another_one_and_says_which() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(&relocation("app-cccc", "pat", "dos"))?;
    conn.execute_batch(&row(1, "task", "app-cccc", "app", "dos"))?;
    conn.execute_batch(
        "INSERT INTO relocation (task, agent, to_drawer, undo_of) VALUES ('app-cccc', 'pat', 'app', 1)",
    )?;
    conn.execute_batch(&row(2, "task", "app-cccc", "dos", "app"))?;
    assert_eq!(
        scalar(&conn, "SELECT drawer FROM task WHERE id = 'app-cccc'")?,
        "app"
    );
    let line = scalar(
        &conn,
        "SELECT detail FROM event WHERE action = 'relocated' ORDER BY id DESC LIMIT 1",
    )?;
    assert_eq!(line, "from dos to app | undo of #1");
    // a relocation is undone once, and the return of a relocation is not undone
    refused(
        &conn,
        "INSERT INTO relocation (task, agent, to_drawer, undo_of) VALUES ('app-cccc', 'pat', 'dos', 1)",
        "UNIQUE constraint failed",
    );
    refused(
        &conn,
        "INSERT INTO relocation (task, agent, to_drawer, undo_of) VALUES ('app-cccc', 'pat', 'dos', 2)",
        "undo",
    );
    Ok(())
}

// a row says where the thing is now and goes to the drawer of its relocation, for a thing that exists.
#[test]
fn a_row_says_where_the_thing_is_and_goes_to_the_drawer_of_its_relocation() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    let memory = memory_of_the_shed(&conn)?;
    let wrong = "a row of a relocation says where the thing is";
    refused(&conn, &row(1, "task", "app-aaaa", "dos", "dos"), wrong);
    refused(&conn, &row(1, "task", "app-aaaa", "home", "dos"), wrong);
    refused(&conn, &row(1, "task", "app-aaaa", "app", "home"), wrong);
    refused(&conn, &row(1, "task", "app-zzzz", "app", "dos"), wrong);
    refused(&conn, &row(1, "memory", "9999", "app", "dos"), wrong);
    refused(&conn, &row(1, "jot", "9999", "app", "dos"), wrong);
    refused(&conn, &row(1, "thing", "app-aaaa", "app", "dos"), wrong);
    conn.execute_batch(&row(1, "memory", &memory, "app", "dos"))?;
    refused(&conn, &row(1, "memory", &memory, "app", "dos"), wrong);
    Ok(())
}

// a row that changes nothing is refused by the table itself, once the rules about the place pass.
#[test]
fn a_row_changes_the_drawer() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(&task("dos-aaaa", "Order the timber", "ana"))?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    refused(
        &conn,
        &row(1, "task", "dos-aaaa", "dos", "dos"),
        "relocation_row_changes_drawer",
    );
    Ok(())
}

// a row is added to the newest relocation only.
#[test]
fn a_row_is_added_to_the_newest_relocation_only() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(&relocation("app-cccc", "pat", "dos"))?;
    conn.execute_batch(&row(1, "task", "app-cccc", "app", "dos"))?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    refused(
        &conn,
        &row(1, "task", "app-aaaa", "app", "dos"),
        "only to the newest relocation",
    );
    refused(
        &conn,
        &row(3, "task", "app-aaaa", "app", "dos"),
        "only to the newest relocation",
    );
    conn.execute_batch(&row(2, "task", "app-aaaa", "app", "dos"))?;
    Ok(())
}

// a task that an agent holds is not relocated: the rule of one active task for each agent and drawer does not break.
#[test]
fn a_task_that_an_agent_holds_is_not_relocated() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(&step("app-aaaa", "ana", "take"))?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    refused(
        &conn,
        &row(1, "task", "app-aaaa", "app", "dos"),
        "held by ana",
    );
    conn.execute_batch(&park("app-aaaa", "ana", "Waiting for wood"))?;
    refused(
        &conn,
        &row(1, "task", "app-aaaa", "app", "dos"),
        "held by ana",
    );
    assert_eq!(
        scalar(&conn, "SELECT drawer FROM task WHERE id = 'app-aaaa'")?,
        "app"
    );
    Ok(())
}

// the drawer of a task, a memory and a jot changes by no other way, also for the personal drawer and after a
// relocation; the message names the way and keeps the words it always had.
#[test]
fn the_drawer_of_a_task_a_memory_and_a_jot_changes_only_through_a_relocation() -> TestResult {
    let (_temp, conn) = house()?;
    let memory = memory_of_the_shed(&conn)?;
    let jot = jot_of_the_shed(&conn)?;
    let by_hand = |conn: &Connection, task: &str, memory: &str, jot: &str, to: &str| {
        refused(
            conn,
            &format!("UPDATE task SET drawer = '{to}' WHERE id = '{task}'"),
            "a task keeps its drawer, author and date",
        );
        refused(
            conn,
            &format!("UPDATE task SET drawer = '{to}' WHERE id = '{task}'"),
            "kioku admin relocate",
        );
        refused(
            conn,
            &format!("UPDATE memory SET drawer = '{to}' WHERE id = {memory}"),
            "a memory cannot be changed",
        );
        refused(
            conn,
            &format!("UPDATE memory SET drawer = '{to}' WHERE id = {memory}"),
            "kioku admin relocate",
        );
        refused(
            conn,
            &format!("UPDATE jot SET drawer = '{to}' WHERE id = {jot}"),
            "a jot cannot be changed, only reviewed",
        );
        refused(
            conn,
            &format!("UPDATE jot SET drawer = '{to}' WHERE id = {jot}"),
            "kioku admin relocate",
        );
    };
    by_hand(&conn, "app-aaaa", &memory, &jot, "dos");
    by_hand(&conn, "app-aaaa", &memory, &jot, "personal");
    relocate_the_shed(&conn)?;
    by_hand(&conn, "app-aaaa", &memory, &jot, "app");
    by_hand(&conn, "app-aaaa", &memory, &jot, "personal");
    by_hand(&conn, "app-bbbb", &memory, &jot, "home");
    assert_eq!(
        scalar(&conn, "SELECT drawer FROM task WHERE id = 'app-aaaa'")?,
        "dos"
    );
    Ok(())
}

// the exception for a relocation changes the drawer, to the drawer of the row, and nothing else: the trigger that
// applies the rows is taken away here so that the rows wait, and the changes are tried by hand.
#[test]
fn a_relocation_row_does_not_let_anything_else_change() -> TestResult {
    let (_temp, conn) = house()?;
    let memory = memory_of_the_shed(&conn)?;
    let jot = jot_of_the_shed(&conn)?;
    conn.execute_batch("DROP TRIGGER relocation_row_applies")?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    let task = "a task keeps its drawer, author and date";
    let mem = "a memory cannot be changed";
    let jotted = "a jot cannot be changed, only reviewed";
    conn.execute_batch(&row(1, "task", "app-aaaa", "app", "dos"))?;
    refused(
        &conn,
        "UPDATE task SET drawer = 'dos', created_at = '2020-01-01T00:00:00.000Z' WHERE id = 'app-aaaa'",
        task,
    );
    refused(
        &conn,
        "UPDATE task SET drawer = 'home' WHERE id = 'app-aaaa'",
        task,
    );
    refused(
        &conn,
        "UPDATE task SET drawer = 'dos' WHERE id = 'app-bbbb'",
        task,
    );
    conn.execute_batch("UPDATE task SET drawer = 'dos' WHERE id = 'app-aaaa'")?;
    conn.execute_batch(&row(1, "memory", &memory, "app", "dos"))?;
    refused(
        &conn,
        &format!("UPDATE memory SET drawer = 'dos', title = 'Another' WHERE id = {memory}"),
        mem,
    );
    refused(
        &conn,
        &format!("UPDATE memory SET drawer = 'home' WHERE id = {memory}"),
        mem,
    );
    refused(
        &conn,
        &format!("UPDATE memory SET drawer = 'dos', state = 'archived' WHERE id = {memory}"),
        mem,
    );
    conn.execute_batch(&format!(
        "UPDATE memory SET drawer = 'dos' WHERE id = {memory}"
    ))?;
    conn.execute_batch(&row(1, "jot", &jot, "app", "dos"))?;
    refused(
        &conn,
        &format!("UPDATE jot SET drawer = 'dos', text = 'Another' WHERE id = {jot}"),
        jotted,
    );
    refused(
        &conn,
        &format!("UPDATE jot SET drawer = 'home' WHERE id = {jot}"),
        jotted,
    );
    conn.execute_batch(&format!("UPDATE jot SET drawer = 'dos' WHERE id = {jot}"))?;
    // the row of the jot is the newest, so the task cannot be changed again with it
    refused(
        &conn,
        "UPDATE task SET drawer = 'dos' WHERE id = 'app-cccc'",
        task,
    );
    Ok(())
}

// a relocation and its rows are never changed or deleted.
#[test]
fn a_relocation_and_its_rows_are_never_changed_or_deleted() -> TestResult {
    let (_temp, conn) = house()?;
    relocate_the_shed(&conn)?;
    refused(
        &conn,
        "UPDATE relocation SET id = id + 100",
        "a relocation cannot be changed",
    );
    refused(
        &conn,
        "UPDATE relocation SET to_drawer = 'home'",
        "a relocation cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM relocation",
        "a relocation cannot be deleted",
    );
    refused(
        &conn,
        "UPDATE relocation_row SET relocation = relocation + 100",
        "a row of a relocation cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM relocation_row",
        "a row of a relocation cannot be deleted",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation")?, "1");
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation_row")?, "4");
    Ok(())
}

// the date of a relocation has its form; the event table admits the action of a relocation only with a task.
#[test]
fn the_date_of_a_relocation_has_its_form_and_its_event_names_a_task() -> TestResult {
    let (_temp, conn) = house()?;
    refused(
        &conn,
        "INSERT INTO relocation (task, agent, to_drawer, at) VALUES ('app-aaaa', 'pat', 'dos', 'yesterday')",
        "relocation_date_has_a_form",
    );
    refused(
        &conn,
        "INSERT INTO event (agent, action) VALUES ('pat', 'relocated')",
        "event_task_is_named",
    );
    conn.execute_batch(
        "INSERT INTO event (agent, action, task) VALUES ('pat', 'relocated', 'app-aaaa')",
    )?;
    Ok(())
}

// the form of the id of a task is still asked at birth, in a house where tasks changed drawer, and the id of a task
// that changed drawer is not asked again.
#[test]
fn the_id_of_a_task_keeps_its_form_at_birth_only() -> TestResult {
    let (_temp, conn) = house()?;
    relocate_the_shed(&conn)?;
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('app-aaa', 'app', 'T', 'x', 'ana')",
        "task_id_has_a_form",
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('dos-aaaa', 'app', 'T', 'x', 'ana')",
        "task_id_has_a_form",
    );
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('dos-aaaa', 'dos', 'T', 'x', 'ana')",
    )?;
    conn.execute_batch("UPDATE task SET title = title WHERE id = 'app-aaaa'")
        .ok();
    assert_eq!(
        scalar(
            &conn,
            "SELECT id || ' ' || drawer FROM task WHERE id = 'app-aaaa'"
        )?,
        "app-aaaa dos"
    );
    Ok(())
}
