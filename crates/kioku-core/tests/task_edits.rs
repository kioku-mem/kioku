//! What the database refuses and records by itself when the text of a task is edited: its title, reason,
//! description and short name.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, abandon, edit, park, ready, refused, scalar, step, task};

const ONLY_EDITS: &str = "only through kioku edit";

// the text of a task is never written by hand: not the title, the reason, the description or the name, and a
// number of edit is no key unless it is the newest edit, of this task, with the text it carries.
#[test]
fn the_text_of_a_task_changes_only_through_an_edit() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    for change in [
        "title = 'By hand'",
        "why = 'By hand'",
        "description = 'By hand'",
        "name = 'By hand'",
    ] {
        refused(
            &conn,
            &format!("UPDATE task SET {change} WHERE id = 'home-aaaa'"),
            ONLY_EDITS,
        );
    }
    conn.execute_batch(&edit("home-aaaa", "ana", "A name", "name", "'Printer'"))?;
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "A description",
        "description",
        "'docs/printer.md'",
    ))?;
    for change in ["name = NULL", "description = NULL"] {
        refused(
            &conn,
            &format!("UPDATE task SET {change} WHERE id = 'home-aaaa'"),
            ONLY_EDITS,
        );
    }
    // the number of an edit that was already applied, or that belongs to another task, is no key
    conn.execute_batch(&edit(
        "home-bbbb",
        "ana",
        "Another",
        "title",
        "'Mend the roof now'",
    ))?;
    refused(
        &conn,
        "UPDATE task SET edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-aaaa'",
        ONLY_EDITS,
    );
    refused(
        &conn,
        "UPDATE task SET title = 'Mend the roof now', edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-aaaa'",
        ONLY_EDITS,
    );
    refused(
        &conn,
        "UPDATE task SET title = 'By hand' WHERE id = 'home-bbbb'",
        ONLY_EDITS,
    );
    let kept = scalar(
        &conn,
        "SELECT title || '|' || name || '|' || description FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(kept, "Fix the printer|Printer|docs/printer.md");
    Ok(())
}

// an edit puts the text it carries on the task and leaves one event, with the text from before and from after of
// each field that changed, in full, and the reason; the fields it does not change stay as they were.
#[test]
fn an_edit_changes_what_it_says_and_the_event_keeps_the_text_from_before() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    let long = "a long reason ".repeat(60);
    conn.execute_batch(&format!(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name) \
         VALUES ('home-aaaa', 'bo', 'Made clearer', 'Repair the printer', '{long}', 'docs/printer.md', 'Printer')"
    ))?;
    let row = scalar(
        &conn,
        "SELECT title || '|' || description || '|' || name FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(row, "Repair the printer|docs/printer.md|Printer");
    let detail = scalar(
        &conn,
        "SELECT agent || '|' || action || '|' || detail FROM event WHERE action = 'edited'",
    )?;
    assert_eq!(
        detail,
        format!(
            "bo|edited|title: \"Fix the printer\" -> \"Repair the printer\" | why: \"Because it is needed\" -> \"{long}\" | description: none -> \"docs/printer.md\" | name: none -> \"Printer\" | reason: Made clearer"
        )
    );
    // the long text from before is kept whole by the next edit
    conn.execute_batch(&edit("home-aaaa", "ana", "Shorter", "why", "'Short'"))?;
    let detail = scalar(
        &conn,
        "SELECT detail FROM event WHERE action = 'edited' ORDER BY id DESC LIMIT 1",
    )?;
    assert_eq!(
        detail,
        format!("why: \"{long}\" -> \"Short\" | reason: Shorter")
    );
    // a field that is taken away is told as none
    conn.execute_batch(&edit("home-aaaa", "ana", "No name", "name", "NULL"))?;
    let detail = scalar(
        &conn,
        "SELECT detail FROM event WHERE action = 'edited' ORDER BY id DESC LIMIT 1",
    )?;
    assert_eq!(detail, "name: \"Printer\" -> none | reason: No name");
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task_edit")?,
        "3",
        "one row for each edit"
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task")?,
        "1",
        "an edit opens no task"
    );
    Ok(())
}

// an edit needs a task that exists, an agent that exists and is not a worker, a reason, something to change, and a
// task that may be edited: not a closed one, and not one that another agent holds.
#[test]
fn an_edit_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    conn.execute_batch(&task("personal-cccc", "A private chore", "kai"))?;
    refused(
        &conn,
        "INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-zzzz', 'ana', 'x', 'T', 'W')",
        "unknown task",
    );
    refused(
        &conn,
        &edit("home-aaaa", "nobody", "x", "title", "'Other'"),
        "unknown agent",
    );
    refused(
        &conn,
        &edit("home-aaaa", "wil", "x", "title", "'Other'"),
        "a worker cannot edit a task",
    );
    refused(
        &conn,
        &edit("personal-cccc", "bo", "x", "title", "'Other'"),
        "only the owner and the agents the owner allowed write in the personal drawer",
    );
    for reason in ["", "   "] {
        refused(
            &conn,
            &edit("home-aaaa", "ana", reason, "title", "'Other'"),
            "a reason is required to edit a task",
        );
    }
    refused(
        &conn,
        &edit("home-aaaa", "ana", "Nothing", "title", "'Fix the printer'"),
        "an edit changes at least one",
    );
    refused(
        &conn,
        &edit("home-aaaa", "ana", "Blank", "title", "'  '"),
        "task_title_is_given",
    );
    refused(
        &conn,
        &edit("home-aaaa", "ana", "Blank", "why", "''"),
        "task_why_is_given",
    );
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    refused(
        &conn,
        &edit("home-aaaa", "bo", "Not mine", "title", "'Other'"),
        "the task is held by ana; leave a note instead",
    );
    conn.execute_batch(&park("home-aaaa", "ana", "Left it"))?;
    refused(
        &conn,
        &edit("home-aaaa", "bo", "Not mine", "title", "'Other'"),
        "the task is held by ana; leave a note instead",
    );
    conn.execute_batch(&edit("home-aaaa", "ana", "Mine", "title", "'Other'"))?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "Dropped"))?;
    for agent in ["ana", "bo"] {
        refused(
            &conn,
            &edit("home-aaaa", agent, "Closed", "title", "'Again'"),
            "kioku reopen",
        );
    }
    conn.execute_batch(&edit(
        "personal-cccc",
        "kai",
        "Allowed",
        "title",
        "'Private errand'",
    ))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_edit")?, "2");
    Ok(())
}

// the short name has at most 32 letters, counted as letters and not as bytes, and neither the name nor the
// description is blank; the description has its limit too.
#[test]
fn a_name_and_a_description_have_their_limits() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    let name = |letters: usize, letter: &str| letter.repeat(letters);
    refused(
        &conn,
        &edit(
            "home-aaaa",
            "ana",
            "Too long",
            "name",
            &format!("'{}'", name(33, "n")),
        ),
        "task_name_has_its_limit",
    );
    refused(
        &conn,
        &format!(
            "INSERT INTO task (id, drawer, title, why, created_by, name) VALUES ('home-bbbb', 'home', 'T', 'x', 'ana', '{}')",
            name(33, "n")
        ),
        "task_name_has_its_limit",
    );
    refused(
        &conn,
        &edit("home-aaaa", "ana", "Blank", "name", "'  '"),
        "task_name_is_given",
    );
    refused(
        &conn,
        &edit("home-aaaa", "ana", "Blank", "description", "''"),
        "task_description_is_given",
    );
    refused(
        &conn,
        &edit(
            "home-aaaa",
            "ana",
            "Too long",
            "description",
            &format!("'{}'", name(601, "d")),
        ),
        "task_description_has_its_limit",
    );
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "Just fits",
        "name",
        &format!("'{}'", name(32, "n")),
    ))?;
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "Letters, not bytes",
        "name",
        "replace(hex(zeroblob(32)), '00', char(241))",
    ))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT length(name) FROM task WHERE id = 'home-aaaa'"
        )?,
        "32"
    );
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "Just fits",
        "description",
        &format!("'{}'", name(600, "d")),
    ))?;
    Ok(())
}

// an edit is never changed or deleted.
#[test]
fn an_edit_is_never_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "Clearer",
        "title",
        "'Repair the printer'",
    ))?;
    refused(
        &conn,
        "UPDATE task_edit SET reason = 'changed'",
        "a task edit cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM task_edit",
        "a task edit cannot be deleted",
    );
    refused(
        &conn,
        "UPDATE event SET agent = 'bo' WHERE action = 'edited'",
        "an event cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM event WHERE action = 'edited'",
        "an event cannot be deleted",
    );
    Ok(())
}

// the index of the words of a task follows its title and its reason when they are edited, and keeps its notes.
#[test]
fn the_index_of_words_follows_the_title_and_the_reason() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'ana', 'The toner is low')",
    )?;
    let found = |word: &str| {
        scalar(
            &conn,
            &format!(
                "SELECT coalesce(group_concat(task), '-') FROM task_fts WHERE task_fts MATCH '\"{word}\"'"
            ),
        )
    };
    assert_eq!(found("printer")?, "home-aaaa");
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "New title",
        "title",
        "'Repair the scanner'",
    ))?;
    assert_eq!(found("scanner")?, "home-aaaa");
    assert_eq!(found("printer")?, "-");
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "New reason",
        "why",
        "'The ink dried'",
    ))?;
    assert_eq!(found("ink")?, "home-aaaa");
    assert_eq!(found("needed")?, "-");
    assert_eq!(found("toner")?, "home-aaaa");
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_fts")?, "1");
    Ok(())
}
