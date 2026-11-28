//! What the database refuses and records by itself when a task is born, changed or deleted.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, abandon, child, debt, finish, park, ready, refused, scalar, step, task};

// a task is born open, with nobody holding it, with the date and the global id the database gives, and its event.
#[test]
fn a_task_is_born_open_with_its_global_id_and_its_event() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    let row = scalar(
        &conn,
        "SELECT state || '|' || coalesce(holder, '-') || '|' || created_by || '|' || debt || '|' || why FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(row, "open|-|ana|0|Because it is needed");
    let house = scalar(&conn, "SELECT value FROM meta WHERE key = 'house_id'")?;
    let uid = scalar(&conn, "SELECT uid FROM task WHERE id = 'home-aaaa'")?;
    assert_eq!(uid, format!("{house}-home-aaaa"));
    let at = scalar(&conn, "SELECT created_at FROM task WHERE id = 'home-aaaa'")?;
    assert_eq!(at.len(), 24, "{at}");
    let event = scalar(
        &conn,
        "SELECT agent || '|' || action || '|' || task || '|' || coalesce(memory, '-') FROM event WHERE action = 'opened'",
    )?;
    assert_eq!(event, "ana|opened|home-aaaa|-");
    Ok(())
}

// a task needs a reason, a title, a drawer, an author who is not a worker, an id with the form of the drawer, and
// it is born open.
#[test]
fn a_task_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    for why in ["''", "'   '", "char(9, 10) || ' '"] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'T', {why}, 'ana')"
            ),
            "task_why_is_given",
        );
    }
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', '  ', 'x', 'ana')",
        "task_title_is_given",
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('nowhere-aaaa', 'nowhere', 'T', 'x', 'ana')",
        "unknown drawer",
    );
    refused(&conn, &task("home-aaaa", "T", "nobody"), "unknown agent");
    refused(&conn, &task("home-aaaa", "T", "wil"), "worker");
    for id in [
        "home-aaa",
        "home-aaaaa",
        "home-AAAA",
        "app-aaaa",
        "aaaa",
        "home_aaaa",
        "home-aa-a",
    ] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task (id, drawer, title, why, created_by) VALUES ('{id}', 'home', 'T', 'x', 'ana')"
            ),
            "task_id_has_a_form",
        );
    }
    for (columns, values) in [
        ("state, holder", "'active', 'ana'"),
        ("holder", "'ana'"),
        ("state", "'closed'"),
        ("result", "'done'"),
        ("close_reason", "'x'"),
        ("proof", "'commit abc1234'"),
        ("note_floor", "3"),
    ] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task (id, drawer, title, why, created_by, {columns}) VALUES ('home-aaaa', 'home', 'T', 'x', 'ana', {values})"
            ),
            "a task is born open",
        );
    }
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, uid) VALUES ('home-aaaa', 'home', 'T', 'x', 'ana', 'a-b')",
        "the global id is assigned by the database",
    );
    let count = scalar(&conn, "SELECT count(*) FROM task")?;
    assert_eq!(count, "0");
    Ok(())
}

// a debt is a child; a parent has to exist and live in the same drawer as its child.
#[test]
fn a_debt_is_a_child_and_a_parent_exists_in_the_same_drawer() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Write the report", "ana"))?;
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, debt) VALUES ('home-bbbb', 'home', 'A debt', 'x', 'ana', 1)",
        "a debt is a child task",
    );
    refused(
        &conn,
        &child("home-bbbb", "home-zzzz", "Child of nothing", "ana"),
        "unknown parent task",
    );
    refused(
        &conn,
        &child("app-bbbb", "home-aaaa", "Child in another drawer", "ana"),
        "a child task lives in the drawer of its parent",
    );
    conn.execute_batch(&debt(
        "home-bbbb",
        "home-aaaa",
        "Write the missing test",
        "ana",
    ))?;
    let marked = scalar(
        &conn,
        "SELECT debt || '|' || parent FROM task WHERE id = 'home-bbbb'",
    )?;
    assert_eq!(marked, "1|home-aaaa");
    Ok(())
}

// two live tasks that are the same by their text are refused, the refusal names the one that is alive, and the
// place in the tree decides what is the same.
#[test]
fn the_same_task_is_not_alive_twice() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    let alive = "the same task is already alive: home-aaaa";
    for title in [
        "Fix the printer",
        "FIX THE PRINTER",
        "  fix the   printer ",
        "fix\tthe\nprinter",
    ] {
        refused(&conn, &task("home-bbbb", title, "bo"), alive);
    }
    conn.execute_batch(&task("app-aaaa", "Fix the printer", "ana"))?;
    // a child of another top task clashes with a top task, and two children of one parent clash
    conn.execute_batch(&task("home-cccc", "Another piece of work", "ana"))?;
    refused(
        &conn,
        &child("home-bbbb", "home-cccc", "Fix the printer", "ana"),
        alive,
    );
    conn.execute_batch(&child("home-dddd", "home-aaaa", "Buy the toner", "ana"))?;
    refused(
        &conn,
        &task("home-eeee", "buy the TONER", "ana"),
        "the same task is already alive: home-dddd",
    );
    refused(
        &conn,
        &child("home-eeee", "home-aaaa", "Buy the toner", "ana"),
        "the same task is already alive: home-dddd",
    );
    // two children of different parents are not the same, and a child may repeat the title of its parent
    conn.execute_batch(&child("home-eeee", "home-cccc", "Buy the toner", "ana"))?;
    conn.execute_batch(&child("home-ffff", "home-aaaa", "Fix the printer", "ana"))?;
    // what is closed does not count
    conn.execute_batch(&abandon("home-cccc", "ana", "Dropped"))?;
    conn.execute_batch(&task("home-gggg", "Another piece of work", "bo"))?;
    Ok(())
}

// a task is never edited or deleted, and its state moves only through the steps.
#[test]
fn a_task_cannot_be_changed_or_deleted_by_hand() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    for change in [
        "drawer = 'app'",
        "created_by = 'bo'",
        "debt = 1",
        "uid = 'x'",
        "created_at = '2020-01-01T00:00:00.000Z'",
        "id = 'home-zzzz'",
    ] {
        refused(
            &conn,
            &format!("UPDATE task SET {change} WHERE id = 'home-aaaa'"),
            "a task keeps its drawer, author and date",
        );
    }
    for change in ["title = 'Changed'", "why = 'Changed'"] {
        refused(
            &conn,
            &format!("UPDATE task SET {change} WHERE id = 'home-aaaa'"),
            "a task changes its title, reason, description or name only through kioku edit",
        );
    }
    for change in [
        "state = 'active', holder = 'ana'",
        "holder = 'bo'",
        "state = 'closed', result = 'done', close_reason = 'x', proof = 'commit abc1234'",
        "close_reason = 'x'",
        "proof = 'commit abc1234'",
        "note_floor = 5",
    ] {
        refused(
            &conn,
            &format!("UPDATE task SET {change} WHERE id = 'home-aaaa'"),
            "a task changes state only through its steps",
        );
    }
    refused(
        &conn,
        "UPDATE task SET holder = 'bo' WHERE id = 'home-bbbb'",
        "a task changes state only through its steps",
    );
    // the parent is the work of moves now, and the rule that guards it says so
    refused(
        &conn,
        "UPDATE task SET parent = 'home-bbbb' WHERE id = 'home-aaaa'",
        "a task changes its parent only through kioku move",
    );
    // the number of a step that belongs to another task, or that was already applied, is no key
    refused(
        &conn,
        "UPDATE task SET state = 'parked', step = (SELECT max(id) FROM task_step) WHERE id = 'home-aaaa'",
        "a task changes state only through its steps",
    );
    refused(
        &conn,
        "UPDATE task SET state = 'parked', step = (SELECT max(id) FROM task_step) WHERE id = 'home-bbbb'",
        "a task changes state only through its steps",
    );
    refused(
        &conn,
        "DELETE FROM task WHERE id = 'home-aaaa'",
        "a task cannot be deleted",
    );
    Ok(())
}

// in the personal drawer the owner and the agents the owner allowed write; nobody else opens, steps or notes.
#[test]
fn the_personal_drawer_asks_for_permission_in_every_way_a_task_is_written() -> TestResult {
    let (_temp, conn) = ready()?;
    let allowed = "only the owner and the agents the owner allowed write in the personal drawer";
    refused(
        &conn,
        &task("personal-aaaa", "A private task", "bo"),
        allowed,
    );
    conn.execute_batch(&task("personal-aaaa", "A private task", "kai"))?;
    conn.execute_batch(&task("personal-bbbb", "Owner task", "pat"))?;
    refused(&conn, &step("personal-aaaa", "bo", "take"), allowed);
    refused(
        &conn,
        "INSERT INTO task_note (task, author, text) VALUES ('personal-aaaa', 'bo', 'x')",
        allowed,
    );
    conn.execute_batch(&step("personal-aaaa", "kai", "take"))?;
    conn.execute_batch(&park("personal-aaaa", "kai", "Left it here"))?;
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('personal-aaaa', 'pat', 'Owner note')",
    )?;
    conn.execute_batch(&finish("personal-bbbb", "pat", "Done"))?;
    Ok(())
}
