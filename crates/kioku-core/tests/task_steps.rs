//! What the database refuses and records by itself when a task is taken, parked or noted.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, abandon, finish, park, ready, refused, reopen, scalar, state, step, task};

// a task goes from open to active, parked with its note, active again, closed and open again, only by steps; each
// step leaves one event, and a parking note is a row of notes.
#[test]
fn the_cycle_of_a_task_runs_by_steps_and_each_step_leaves_its_event() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    conn.execute_batch(&park("home-aaaa", "ana", "Waiting for the part"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked ana");
    let note = scalar(
        &conn,
        "SELECT author || '|' || text || '|' || parking || '|' || (step = (SELECT max(id) FROM task_step)) FROM task_note WHERE task = 'home-aaaa'",
    )?;
    assert_eq!(note, "ana|Waiting for the part|1|1");
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    conn.execute_batch(&finish("home-aaaa", "ana", "It prints again"))?;
    let closed = scalar(
        &conn,
        "SELECT state || '|' || result || '|' || holder || '|' || close_reason || '|' || proof FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(closed, "closed|done|ana|It prints again|commit abc1234");
    conn.execute_batch(&reopen("home-aaaa", "ana", "It broke again"))?;
    let open = scalar(
        &conn,
        "SELECT state || '|' || coalesce(holder, '-') || '|' || coalesce(result, '-') || '|' || coalesce(proof, '-') || '|' || coalesce(close_reason, '-') || '|' || note_floor FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(open, "open|-|-|-|-|1");
    let kept = scalar(
        &conn,
        "SELECT step = (SELECT max(id) FROM task_step) FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(kept, "1");
    let events = scalar(
        &conn,
        "SELECT group_concat(agent || ':' || action, ',') FROM (SELECT agent, action FROM event WHERE task = 'home-aaaa' ORDER BY id)",
    )?;
    assert_eq!(
        events,
        "ana:opened,ana:taken,ana:parked,ana:taken,ana:closed,ana:reopened"
    );
    let linked = scalar(
        &conn,
        "SELECT count(*) FROM event WHERE task = 'home-aaaa' AND ((action IN ('taken', 'closed', 'reopened') AND step IS NOT NULL AND note IS NULL) OR (action = 'parked' AND step IS NOT NULL AND note IS NOT NULL))",
    )?;
    assert_eq!(linked, "5");
    Ok(())
}

// a step that does not fit the state of the task, or is not well formed, is refused.
#[test]
fn a_step_that_does_not_fit_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Never taken", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Taken", "ana"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&task("app-cccc", "Parked", "ana"))?;
    conn.execute_batch(&step("app-cccc", "ana", "take"))?;
    conn.execute_batch(&park("app-cccc", "ana", "Left it"))?;
    refused(&conn, &step("home-zzzz", "ana", "take"), "unknown task");
    refused(&conn, &step("home-aaaa", "nobody", "take"), "unknown agent");
    refused(&conn, &step("home-aaaa", "wil", "take"), "worker");
    refused(
        &conn,
        &step("home-aaaa", "ana", "dance"),
        "task_step_action_is_known",
    );
    refused(
        &conn,
        &park("home-aaaa", "ana", "It was never taken"),
        "only an active task can be parked",
    );
    refused(
        &conn,
        &park("app-cccc", "ana", "Again"),
        "only an active task can be parked",
    );
    for note in ["''", "'   '", "char(10)"] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task_step (task, agent, action, note) VALUES ('home-bbbb', 'ana', 'park', {note})"
            ),
            "a parking note is required",
        );
    }
    refused(
        &conn,
        &step("home-bbbb", "ana", "park"),
        "a parking note is required",
    );
    refused(
        &conn,
        &step("home-bbbb", "ana", "take"),
        "the task is already active",
    );
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action, at) VALUES ('home-aaaa', 'bo', 'take', '2020')",
        "task_step_date_has_a_form",
    );
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    assert_eq!(state(&conn, "home-bbbb")?, "active ana");
    assert_eq!(state(&conn, "app-cccc")?, "parked ana");
    Ok(())
}

// the task another agent holds, active or parked, is taken, parked or closed by nobody else.
#[test]
fn the_task_another_agent_holds_does_not_move() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Taken", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&task("app-bbbb", "Parked", "ana"))?;
    conn.execute_batch(&step("app-bbbb", "ana", "take"))?;
    conn.execute_batch(&park("app-bbbb", "ana", "Left it"))?;
    for id in ["home-aaaa", "app-bbbb"] {
        refused(&conn, &step(id, "bo", "take"), "the task is held by ana");
        refused(
            &conn,
            &park(id, "bo", "Not mine"),
            "the task is held by ana",
        );
        refused(
            &conn,
            &abandon(id, "bo", "Not mine"),
            "the task is held by ana",
        );
        refused(
            &conn,
            &finish(id, "bo", "Not mine"),
            "the task is held by ana",
        );
    }
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    assert_eq!(state(&conn, "app-bbbb")?, "parked ana");
    // the holder takes a parked task again, and anybody closes a task that nobody holds
    conn.execute_batch(&step("app-bbbb", "ana", "take"))?;
    conn.execute_batch(&task("home-cccc", "Unclaimed", "ana"))?;
    conn.execute_batch(&abandon("home-cccc", "bo", "Not needed"))?;
    assert_eq!(state(&conn, "home-cccc")?, "closed bo");
    Ok(())
}

// a closed task is told closed and takes no step but reopening.
#[test]
fn a_closed_task_changes_only_by_reopening() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Closed one", "ana"))?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "Dropped"))?;
    let only = "a closed task changes only by reopening it";
    for agent in ["ana", "bo"] {
        refused(&conn, &step("home-aaaa", agent, "take"), only);
        refused(&conn, &park("home-aaaa", agent, "x"), only);
        refused(&conn, &abandon("home-aaaa", agent, "Again"), only);
        refused(&conn, &finish("home-aaaa", agent, "Again"), only);
    }
    refused(
        &conn,
        "UPDATE task SET close_reason = 'Changed' WHERE id = 'home-aaaa'",
        "a task changes state only through its steps",
    );
    Ok(())
}

// an agent holds one active task in each drawer, and the base says which one.
#[test]
fn an_agent_holds_one_active_task_per_drawer() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "One"),
        ("home-bbbb", "Two"),
        ("app-aaaa", "Three"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    refused(
        &conn,
        &step("home-bbbb", "ana", "take"),
        "the agent already holds an active task in this drawer: home-aaaa",
    );
    conn.execute_batch(&step("app-aaaa", "ana", "take"))?;
    conn.execute_batch(&step("home-bbbb", "bo", "take"))?;
    conn.execute_batch(&park("home-aaaa", "ana", "Moving on"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    Ok(())
}

// a note is written by anybody who is not a worker, on any task, changes nothing and leaves one event.
#[test]
fn a_note_is_signed_changes_nothing_and_leaves_one_event() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    let before = scalar(&conn, "SELECT count(*) FROM event")?;
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A hint from another agent')",
    )?;
    let after = scalar(&conn, "SELECT count(*) FROM event")?;
    assert_eq!(after.parse::<i64>()?, before.parse::<i64>()? + 1);
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    let event = scalar(
        &conn,
        "SELECT agent || '|' || action || '|' || task || '|' || (note = (SELECT max(id) FROM task_note)) || '|' || coalesce(step, '-') FROM event ORDER BY id DESC LIMIT 1",
    )?;
    assert_eq!(event, "bo|noted|home-aaaa|1|-");
    // a closed task takes notes too
    conn.execute_batch(&finish("home-aaaa", "ana", "Done"))?;
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'ana', 'A late word')",
    )?;
    Ok(())
}

// a note needs a task that exists, an author who exists and is not a worker, a text, and a parking mark only from
// the step that parks.
#[test]
fn a_note_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    let note = |task: &str, author: &str, text: &str| {
        format!(
            "INSERT INTO task_note (task, author, text) VALUES ('{task}', '{author}', '{text}')"
        )
    };
    refused(&conn, &note("home-zzzz", "ana", "x"), "unknown task");
    refused(&conn, &note("home-aaaa", "nobody", "x"), "unknown author");
    refused(&conn, &note("home-aaaa", "wil", "x"), "worker");
    for text in ["", "   "] {
        refused(
            &conn,
            &note("home-aaaa", "ana", text),
            "task_note_text_is_not_empty",
        );
    }
    refused(
        &conn,
        "INSERT INTO task_note (task, author, text, parking) VALUES ('home-aaaa', 'ana', 'x', 1)",
        "a parking note comes only from parking the task",
    );
    refused(
        &conn,
        "INSERT INTO task_note (task, author, text, step) VALUES ('home-aaaa', 'ana', 'x', (SELECT max(id) FROM task_step))",
        "a parking note comes only from parking the task",
    );
    let notes = scalar(&conn, "SELECT count(*) FROM task_note")?;
    assert_eq!(notes, "0");
    Ok(())
}

// steps, notes and events are never changed or deleted.
#[test]
fn steps_and_notes_cannot_be_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&park("home-aaaa", "ana", "Left it"))?;
    refused(
        &conn,
        "UPDATE task_step SET agent = 'bo'",
        "a task step cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM task_step",
        "a task step cannot be deleted",
    );
    refused(
        &conn,
        "UPDATE task_note SET text = 'changed'",
        "a task note cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM task_note",
        "a task note cannot be deleted",
    );
    refused(
        &conn,
        "DELETE FROM event WHERE task = 'home-aaaa'",
        "an event cannot be deleted",
    );
    Ok(())
}
