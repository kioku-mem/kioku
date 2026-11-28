//! What the database holds by itself about ideas: the mark of an idea is written once, an idea is born like any
//! task, it does not take the place of the task an agent holds in progress, and an idea, a task of work and the
//! parent of the ideas keep their own company when the same task is looked for.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, abandon, park, ready, refused, reopen, scalar, state, step, task};

/// The statement that opens a task with the idea mark `mark`.
fn marked(id: &str, title: &str, by: &str, mark: i64) -> String {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    format!(
        "INSERT INTO task (id, drawer, title, why, created_by, idea) VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', '{by}', {mark})"
    )
}

// a task is born with the mark 0 unless it says otherwise, the mark is 0, 1 or 2, and an idea leaves the events of
// any task.
#[test]
fn a_task_has_a_mark_that_is_zero_one_or_two() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    assert_eq!(
        scalar(&conn, "SELECT idea FROM task WHERE id = 'home-aaaa'")?,
        "0"
    );
    conn.execute_batch(&marked("home-bbbb", "Ideas of home", "ana", 2))?;
    conn.execute_batch(&marked("home-cccc", "A quieter fan", "ana", 1))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT group_concat(idea) FROM (SELECT idea FROM task ORDER BY id)"
        )?,
        "0,2,1"
    );
    refused(
        &conn,
        &marked("home-dddd", "Another thought", "ana", 3),
        "CHECK constraint failed",
    );
    refused(
        &conn,
        &marked("home-dddd", "Another thought", "ana", -1),
        "CHECK constraint failed",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task")?, "3");
    Ok(())
}

// the mark of a task that exists is neither put nor taken off, in any direction and for any value.
#[test]
fn the_mark_of_an_idea_cannot_be_put_or_taken_off() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    conn.execute_batch(&marked("home-bbbb", "A quieter fan", "ana", 1))?;
    conn.execute_batch(&marked("home-cccc", "Ideas of home", "ana", 2))?;
    let why = "the idea mark of a task cannot change";
    for (id, set) in [
        ("home-aaaa", 1),
        ("home-aaaa", 2),
        ("home-bbbb", 0),
        ("home-bbbb", 2),
        ("home-cccc", 0),
        ("home-cccc", 1),
    ] {
        refused(
            &conn,
            &format!("UPDATE task SET idea = {set} WHERE id = '{id}'"),
            why,
        );
    }
    refused(
        &conn,
        "UPDATE task SET idea = 0, title = 'Changed' WHERE id = 'home-bbbb'",
        why,
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT group_concat(idea) FROM (SELECT idea FROM task ORDER BY id)"
        )?,
        "0,1,2"
    );
    // the steps of the cycle write the task without touching the mark
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&park("home-bbbb", "ana", "idea"))?;
    assert_eq!(
        scalar(&conn, "SELECT idea FROM task WHERE id = 'home-bbbb'")?,
        "1"
    );
    Ok(())
}

// an idea is born open and held by nobody, like any task; it is taken and parked with the note idea by the steps
// that already exist, and its events are the ones of any task.
#[test]
fn an_idea_is_born_open_and_is_parked_by_the_steps_of_any_task() -> TestResult {
    let (_temp, conn) = ready()?;
    for columns in [
        "state, holder",
        "state, holder, result, close_reason",
        "holder",
    ] {
        let values = match columns {
            "state, holder" => "'parked', 'ana'",
            "state, holder, result, close_reason" => "'closed', 'ana', 'abandoned', 'No'",
            _ => "'ana'",
        };
        refused(
            &conn,
            &format!(
                "INSERT INTO task (id, drawer, title, why, created_by, idea, {columns}) VALUES ('home-aaaa', 'home', 'A thought', 'x', 'ana', 1, {values})"
            ),
            "a task is born open",
        );
    }
    conn.execute_batch(&marked("home-bbbb", "A quieter fan", "ana", 1))?;
    assert_eq!(state(&conn, "home-bbbb")?, "open -");
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&park("home-bbbb", "ana", "idea"))?;
    assert_eq!(state(&conn, "home-bbbb")?, "parked ana");
    assert_eq!(
        scalar(
            &conn,
            "SELECT group_concat(e.agent || ':' || e.action || ':' || coalesce((SELECT text FROM task_note WHERE id = e.note), '-'), ',') FROM (SELECT * FROM event WHERE task = 'home-bbbb' ORDER BY id) AS e"
        )?,
        "ana:opened:-,ana:taken:-,ana:parked:idea"
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task")?, "1");
    Ok(())
}

// an idea does not take the place of the task in progress: taking an idea while holding a task, or a task while
// holding only ideas, is allowed; a task still stops the taking of another task, and the refusal names the task,
// not the idea that sorts first.
#[test]
fn an_idea_does_not_take_the_place_of_the_task_in_progress() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&marked("home-aaaa", "A quieter fan", "ana", 1))?;
    conn.execute_batch(&marked("home-bbbb", "Plant a pear tree", "ana", 1))?;
    conn.execute_batch(&task("home-cccc", "Mend the roof", "ana"))?;
    conn.execute_batch(&task("home-dddd", "Paint the gate", "ana"))?;
    // two ideas and a task in progress together
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&step("home-cccc", "ana", "take"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM task WHERE state = 'active' AND holder = 'ana'"
        )?,
        "3"
    );
    // a second task is stopped by the first, and the message names the task
    refused(
        &conn,
        &step("home-dddd", "ana", "take"),
        "the agent already holds an active task in this drawer: home-cccc",
    );
    // the idea is let through while the task is in progress, and the task after the ideas are parked
    conn.execute_batch(&park("home-cccc", "ana", "Moving on"))?;
    conn.execute_batch(&step("home-dddd", "ana", "take"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    assert_eq!(state(&conn, "home-dddd")?, "active ana");
    Ok(())
}

// the mother of the ideas is a task for the rule of one in progress: it is not an idea.
#[test]
fn the_parent_of_the_ideas_is_not_an_idea_for_the_rule_of_one_in_progress() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&marked("home-aaaa", "Ideas of home", "ana", 2))?;
    conn.execute_batch(&task("home-bbbb", "Mend the roof", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    refused(
        &conn,
        &step("home-bbbb", "ana", "take"),
        "the agent already holds an active task in this drawer: home-aaaa",
    );
    Ok(())
}

// the same task is not alive twice, and each mark keeps its own company: two ideas are the same, two parents of
// the ideas are the same, but a task that is called like an idea or like the parent of the ideas is a task.
#[test]
fn an_idea_a_task_and_the_parent_of_the_ideas_are_the_same_only_among_their_own() -> TestResult {
    let (_temp, conn) = ready()?;
    // the ids are in an order that lets a refusal name the wrong task if the marks are not compared: each task of
    // work that has the words of an idea or of the parent of the ideas sorts before it
    conn.execute_batch(&task("home-aaaa", "Ideas of home", "bo"))?;
    conn.execute_batch(&marked("home-bbbb", "Ideas of home", "ana", 2))?;
    conn.execute_batch(&task("home-cccc", "a QUIETER fan", "bo"))?;
    conn.execute_batch(
        "INSERT INTO task (id, drawer, parent, title, why, created_by, idea) VALUES ('home-dddd', 'home', 'home-bbbb', 'A quieter fan', 'x', 'ana', 1)",
    )?;
    conn.execute_batch(&task("app-aaaa", "Ideas of app", "bo"))?;
    conn.execute_batch(&marked("app-bbbb", "Ideas of app", "ana", 2))?;
    // an idea named like a task is let through too
    conn.execute_batch(
        "INSERT INTO task (id, drawer, parent, title, why, created_by, idea) VALUES ('home-eeee', 'home', 'home-bbbb', 'MEND   the roof', 'x', 'ana', 1)",
    )?;
    conn.execute_batch(&task("home-ffff", "Mend the roof", "bo"))?;
    // the same idea twice, the same parent twice and the same task twice are refused, naming the one alive
    refused(
        &conn,
        "INSERT INTO task (id, drawer, parent, title, why, created_by, idea) VALUES ('home-gggg', 'home', 'home-bbbb', 'A  QUIETER fan', 'x', 'bo', 1)",
        "the same task is already alive: home-dddd",
    );
    refused(
        &conn,
        &marked("home-gggg", "ideas of HOME", "bo", 2),
        "the same task is already alive: home-bbbb",
    );
    refused(
        &conn,
        &task("home-gggg", "mend the roof", "bo"),
        "the same task is already alive: home-ffff",
    );
    refused(
        &conn,
        &task("home-gggg", "ideas OF home", "bo"),
        "the same task is already alive: home-aaaa",
    );
    // what is closed does not count: a new parent may be made when the old one is closed
    conn.execute_batch(&abandon("home-bbbb", "ana", "Dropped"))?;
    conn.execute_batch(&marked("home-gggg", "Ideas of home", "bo", 2))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task")?, "9");
    Ok(())
}

// reopening follows the same company: a closed idea is not reopened while the same idea is alive, and is reopened
// while only a task of the same words is alive; a closed task is reopened while an idea of its words is alive.
#[test]
fn reopening_looks_for_the_same_only_among_its_own_mark() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&marked("home-aaaa", "A quieter fan", "ana", 1))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "Not now"))?;
    conn.execute_batch(&task("home-bbbb", "a quieter fan", "bo"))?;
    conn.execute_batch(&reopen("home-aaaa", "ana", "Now it makes sense"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    // the same idea, written again while the first is closed, stops the reopening of the first
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "Not now"))?;
    conn.execute_batch(&marked("home-cccc", "a QUIETER fan", "bo", 1))?;
    refused(
        &conn,
        &reopen("home-aaaa", "ana", "Again"),
        "the same task is already alive: home-cccc",
    );
    // a task is reopened while an idea of its words lives
    conn.execute_batch(&step("home-bbbb", "bo", "take"))?;
    conn.execute_batch(&abandon("home-bbbb", "bo", "Done with it"))?;
    conn.execute_batch(&reopen("home-bbbb", "bo", "More to do"))?;
    assert_eq!(state(&conn, "home-bbbb")?, "open -");
    Ok(())
}
