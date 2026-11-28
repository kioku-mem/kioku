//! What the database refuses and does by itself when a task that waits for the owner of the house is changed: edited,
//! given to somebody or taken from the owner, moved, put in order or marked stuck. The change goes only with the
//! phrase of the owner, which is a decision of the task, the newest memory of the house, linked to the change.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use owner::{decide, owner_task, phrase};
use tasks::{TestResult, edit, hand, ready, refused, scalar, state, task};

const EDIT: &str = "a task that waits for the owner changes its title, reason, description, done-when or memory only with the phrase";
const GIVE: &str = "a task is given to the owner or taken from the owner only with the phrase";
const NOBODY: &str = "a task goes to the owner only while nobody holds it";
const MOVE: &str = "a task that waits for the owner moves only with the phrase";
const ORDER: &str = "a task that waits for the owner is put in order only with the phrase";
const DROP: &str = "a task that waits for the owner loses its order only with the phrase";
const STUCK: &str =
    "a task that waits for the owner is marked stuck or cleared only with the phrase";
const MARK: &str = "the owner mark of a task changes only when it is handed over";

fn move_to(task: &str, agent: &str, parent: &str) -> String {
    format!(
        "INSERT INTO task_move (task, agent, to_parent, reason) VALUES ('{task}', '{agent}', '{parent}', 'By hand')"
    )
}

fn after(task: &str, agent: &str, earlier: &str) -> String {
    format!(
        "INSERT INTO task_after (task, earlier, agent, reason) VALUES ('{task}', '{earlier}', '{agent}', 'By hand')"
    )
}

fn drop_after(task: &str, agent: &str, earlier: &str) -> String {
    format!(
        "INSERT INTO task_after_drop (task, earlier, agent, reason) VALUES ('{task}', '{earlier}', '{agent}', 'By hand')"
    )
}

fn stuck(task: &str, agent: &str, missing: &str) -> String {
    format!("INSERT INTO task_stuck (task, agent, missing) VALUES ('{task}', '{agent}', {missing})")
}

fn done_when(task: &str, agent: &str) -> String {
    format!(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name, done_when) \
         SELECT id, '{agent}', 'By hand', title, why, description, name, 'It rains no more' FROM task WHERE id = '{task}'"
    )
}

// the short name of a task of the owner changes without a phrase, by anybody; the title, the reason, the description,
// the done-when and the memory it comes from do not, whoever holds the task.
#[test]
fn the_name_of_a_task_of_the_owner_needs_no_phrase_and_the_rest_does() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    conn.execute_batch(&edit(
        "home-oaaa",
        "ana",
        "For the panel",
        "name",
        "'Cover'",
    ))?;
    assert_eq!(
        scalar(&conn, "SELECT name FROM task WHERE id = 'home-oaaa'")?,
        "Cover"
    );
    for (column, value) in [
        ("title", "'Another look'"),
        ("why", "'Another why'"),
        ("description", "'docs/cover.md'"),
    ] {
        refused(
            &conn,
            &edit("home-oaaa", "bo", "By hand", column, value),
            EDIT,
        );
    }
    refused(&conn, &done_when("home-oaaa", "bo"), EDIT);
    refused(
        &conn,
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name, decision) \
         SELECT id, 'bo', 'By hand', title, why, description, name, 1 FROM task WHERE id = 'home-oaaa'",
        EDIT,
    );
    assert_eq!(
        scalar(&conn, "SELECT title FROM task WHERE id = 'home-oaaa'")?,
        "Ask about home-oaaa"
    );
    Ok(())
}

// a nothing, a lesson, a decision that is older than the change or one of another task is not the phrase.
#[test]
fn what_is_not_a_new_decision_of_the_task_is_not_the_phrase() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    owner_task(&conn, "home-oaab", "bo")?;
    let title = edit("home-oaaa", "bo", "By hand", "title", "'Changed by hand'");
    conn.execute_batch(
        "INSERT INTO memory (drawer, task, kind, title, body, owner) VALUES ('home', 'home-oaaa', 'lesson', 'A lesson', 'Tall banner', 'bo')",
    )?;
    refused(&conn, &title, EDIT);
    // an old decision of the task, saved but not linked to the change, is not the phrase
    decide(&conn, "home-oaaa", "bo", "Older phrase")?;
    refused(&conn, &title, EDIT);
    // the phrase of another task does not move this one
    phrase(&conn, "home-oaab", "bo", "For the other one")?;
    refused(&conn, &title, EDIT);
    // nor does a phrase of another agent
    phrase(&conn, "home-oaaa", "ana", "Said by ana")?;
    refused(&conn, &title, EDIT);
    // a phrase stops being the phrase when something else is saved after it
    phrase(&conn, "home-oaaa", "bo", "Said by bo")?;
    decide(&conn, "home-oaaa", "bo", "Said after")?;
    refused(&conn, &title, EDIT);
    assert_eq!(
        scalar(&conn, "SELECT title FROM task WHERE id = 'home-oaaa'")?,
        "Ask about home-oaaa"
    );
    // the new decision of the task, linked to the change, lets it pass and the task stays parked and the owner's
    phrase(&conn, "home-oaaa", "bo", "The owner agrees")?;
    conn.execute_batch(&title)?;
    assert_eq!(
        scalar(&conn, "SELECT title FROM task WHERE id = 'home-oaaa'")?,
        "Changed by hand"
    );
    assert_eq!(state(&conn, "home-oaaa")?, "parked pat");
    Ok(())
}

// the owner changes what is his without a phrase, and an ordinary task needs none.
#[test]
fn the_owner_and_an_ordinary_task_need_no_phrase() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    conn.execute_batch(&edit("home-oaaa", "pat", "I decide", "title", "'My title'"))?;
    conn.execute_batch(&task("home-aaaa", "An ordinary one", "bo"))?;
    conn.execute_batch(&edit(
        "home-aaaa",
        "ana",
        "Clearer",
        "title",
        "'A clearer one'",
    ))?;
    assert_eq!(
        scalar(&conn, "SELECT title FROM task WHERE id = 'home-aaaa'")?,
        "A clearer one"
    );
    Ok(())
}

// giving an open task to the owner and taking a task from the owner need the phrase of whoever does it, the owner
// passes his own without it, the mark follows the handing over and a task that somebody holds does not go to him.
#[test]
fn giving_and_taking_a_task_of_the_owner_needs_the_phrase() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "An ordinary one", "ana"))?;
    refused(&conn, &hand("home-aaaa", "bo", "pat", "By hand"), GIVE);
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    phrase(&conn, "home-aaaa", "bo", "Hand it to me")?;
    conn.execute_batch(&hand("home-aaaa", "bo", "pat", "He should decide"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked pat");
    assert_eq!(
        scalar(&conn, "SELECT for_owner FROM task WHERE id = 'home-aaaa'")?,
        "1"
    );
    decide(&conn, "home-aaaa", "bo", "Something said later")?;
    refused(&conn, &hand("home-aaaa", "ana", "bo", "By hand"), GIVE);
    refused(&conn, &hand("home-aaaa", "bo", "ana", "By hand"), GIVE);
    phrase(&conn, "home-aaaa", "bo", "Bo, you do this one")?;
    conn.execute_batch(&hand("home-aaaa", "bo", "bo", "The owner gave it to me"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked bo");
    assert_eq!(
        scalar(&conn, "SELECT for_owner FROM task WHERE id = 'home-aaaa'")?,
        "0"
    );
    // the owner passes his own task without a phrase, and gives himself an open one
    owner_task(&conn, "home-oaaa", "bo")?;
    conn.execute_batch(&hand("home-oaaa", "pat", "ana", "You do it"))?;
    assert_eq!(state(&conn, "home-oaaa")?, "parked ana");
    assert_eq!(
        scalar(&conn, "SELECT for_owner FROM task WHERE id = 'home-oaaa'")?,
        "0"
    );
    conn.execute_batch(&task("home-aaab", "Another ordinary one", "ana"))?;
    conn.execute_batch(&hand("home-aaab", "pat", "pat", "I take it"))?;
    assert_eq!(
        scalar(&conn, "SELECT for_owner FROM task WHERE id = 'home-aaab'")?,
        "1"
    );
    Ok(())
}

// a task that somebody holds does not go to the owner, with a phrase or without it.
#[test]
fn a_task_that_somebody_holds_does_not_go_to_the_owner() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "An ordinary one", "ana"))?;
    conn.execute_batch(&tasks::step("home-aaaa", "bo", "take"))?;
    phrase(&conn, "home-aaaa", "ana", "Hand it to me")?;
    refused(&conn, &hand("home-aaaa", "ana", "pat", "By hand"), NOBODY);
    refused(
        &conn,
        &hand("home-aaaa", "pat", "pat", "By himself"),
        NOBODY,
    );
    assert_eq!(state(&conn, "home-aaaa")?, "active bo");
    Ok(())
}

// the mark of a task of the owner is not written by hand: it changes only with a handing over that goes to the owner or
// leaves him, whatever else the update says.
#[test]
fn the_owner_mark_changes_only_with_a_handing_over() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "An ordinary one", "ana"))?;
    owner_task(&conn, "home-oaaa", "bo")?;
    refused(
        &conn,
        "UPDATE task SET for_owner = 1 WHERE id = 'home-aaaa'",
        MARK,
    );
    refused(
        &conn,
        "UPDATE task SET for_owner = 0 WHERE id = 'home-oaaa'",
        MARK,
    );
    refused(
        &conn,
        "UPDATE task SET for_owner = 0, holder = 'ana' WHERE id = 'home-oaaa'",
        MARK,
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT group_concat(id || for_owner, ',') FROM (SELECT id, for_owner FROM task ORDER BY id)"
        )?,
        "home-aaaa0,home-oaaa1"
    );
    refused(
        &conn,
        "UPDATE task SET holder = 'ana' WHERE id = 'home-oaaa'",
        "a task changes state only through its steps or a handing over",
    );
    Ok(())
}

// moving a task of the owner, putting it in order and taking its order away need the phrase; the owner does them
// without it.
#[test]
fn moving_and_ordering_a_task_of_the_owner_needs_the_phrase() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "A parent", "ana"))?;
    conn.execute_batch(&task("home-aaab", "An earlier one", "ana"))?;
    owner_task(&conn, "home-oaaa", "bo")?;
    refused(&conn, &move_to("home-oaaa", "bo", "home-aaaa"), MOVE);
    refused(&conn, &after("home-oaaa", "bo", "home-aaab"), ORDER);
    refused(&conn, &drop_after("home-oaaa", "bo", "home-aaab"), DROP);
    phrase(&conn, "home-oaaa", "bo", "Hang it there")?;
    conn.execute_batch(&move_to("home-oaaa", "bo", "home-aaaa"))?;
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-oaaa'")?,
        "home-aaaa"
    );
    phrase(&conn, "home-oaaa", "bo", "Put it after that one")?;
    conn.execute_batch(&after("home-oaaa", "bo", "home-aaab"))?;
    phrase(&conn, "home-oaaa", "bo", "Not after any more")?;
    conn.execute_batch(&drop_after("home-oaaa", "bo", "home-aaab"))?;
    assert_eq!(state(&conn, "home-oaaa")?, "parked pat");
    conn.execute_batch(&move_to("home-oaaa", "pat", "home-aaab"))?;
    conn.execute_batch(&after("home-oaaa", "pat", "home-aaaa"))?;
    conn.execute_batch(&drop_after("home-oaaa", "pat", "home-aaaa"))?;
    // an ordinary task is moved by anybody who may write in its drawer
    conn.execute_batch(&move_to("home-aaab", "bo", "home-aaaa"))?;
    Ok(())
}

// marking a task of the owner stuck, and taking the mark away, need the phrase; the owner does them without it.
#[test]
fn marking_a_task_of_the_owner_stuck_needs_the_phrase() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    refused(&conn, &stuck("home-oaaa", "bo", "'An answer'"), STUCK);
    phrase(&conn, "home-oaaa", "bo", "It waits for my answer")?;
    conn.execute_batch(&stuck("home-oaaa", "bo", "'An answer'"))?;
    decide(&conn, "home-oaaa", "bo", "Something said later")?;
    refused(&conn, &stuck("home-oaaa", "bo", "NULL"), STUCK);
    conn.execute_batch(&stuck("home-oaaa", "pat", "NULL"))?;
    conn.execute_batch(&stuck("home-oaaa", "pat", "'Another answer'"))?;
    assert_eq!(
        scalar(&conn, "SELECT stuck FROM task WHERE id = 'home-oaaa'")?,
        "Another answer"
    );
    Ok(())
}
