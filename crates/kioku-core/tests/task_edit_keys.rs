//! The number of an edit is the only key to the text of a task, and each part of that key is checked on its own: that
//! the edit is the newest, that it is of this task, and that the text of the task is the text the edit carries.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, edit, ready, refused, scalar, task};

const ONLY_EDITS: &str = "only through kioku edit";

// an old edit of the same task is no key, even with the text it carries.
#[test]
fn an_old_edit_of_the_task_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "First",
        "title",
        "'Fix the big printer'",
    ))?;
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "Second",
        "title",
        "'Fix the small printer'",
    ))?;
    refused(
        &conn,
        "UPDATE task SET title = 'Fix the big printer', edit = (SELECT min(id) FROM task_edit) WHERE id = 'home-aaaa'",
        ONLY_EDITS,
    );
    assert_eq!(
        scalar(&conn, "SELECT title FROM task WHERE id = 'home-aaaa'")?,
        "Fix the small printer"
    );
    Ok(())
}

// the newest edit of another task is no key, even when the text it carries is the text the change asks for.
#[test]
fn the_edit_of_another_task_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    conn.execute_batch(&edit(
        "home-bbbb",
        "ana",
        "Another",
        "title",
        "'Mend the roof now'",
    ))?;
    refused(
        &conn,
        "UPDATE task SET title = 'Mend the roof now', edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-aaaa'",
        ONLY_EDITS,
    );
    assert_eq!(
        scalar(&conn, "SELECT title FROM task WHERE id = 'home-aaaa'")?,
        "Fix the printer"
    );
    Ok(())
}

// the text of the task has to be the text of the edit, each part of it: the rule that applies the edit is taken out
// of the house of this test so that the number can be forged with a text that is one part off.
#[test]
fn the_text_of_a_task_is_the_text_of_its_edit() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch("DROP TRIGGER task_edit_applies")?;
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "A new title",
        "title",
        "'Fix the big printer'",
    ))?;
    let text = |title: &str, why: &str, description: &str, name: &str| {
        format!(
            "UPDATE task SET title = {title}, why = {why}, description = {description}, name = {name}, \
             edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-aaaa'"
        )
    };
    let (title, why) = ("'Fix the big printer'", "'Because it is needed'");
    for forged in [
        text("'Forged'", why, "NULL", "NULL"),
        text(title, "'Forged'", "NULL", "NULL"),
        text(title, why, "'Forged'", "NULL"),
        text(title, why, "NULL", "'Forged'"),
    ] {
        refused(&conn, &forged, ONLY_EDITS);
    }
    conn.execute_batch(&text(title, why, "NULL", "NULL"))?;
    assert_eq!(
        scalar(&conn, "SELECT title FROM task WHERE id = 'home-aaaa'")?,
        "Fix the big printer"
    );
    Ok(())
}
