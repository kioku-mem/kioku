//! What the database refuses and does by itself for a task that waits for the owner of the house: how it is born, who
//! closes, takes and reopens it, and what a closing leaves on it. The program is skipped on purpose: every statement
//! is written by hand, so each rule stands on its own.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide behind
//! another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use owner::{decide, owner_task};
use tasks::{TestResult, abandon, finish, park, ready, refused, reopen, scalar, state, step, task};

const BORN: &str = "an owner task is born parked and held by the owner of the house";
const BORN_OPEN: &str = "a task is born open, with nobody holding it";
const CLOSE: &str =
    "a task that waits for the owner is closed with the phrase of whoever closes it";
const HELD: &str = "the task is held by pat";
const CLOSER: &str = "a task is reopened by the agent who closed it: ";
const PARKING: &str = "a parking note comes only from parking the task or handing it over";

fn close_with(task: &str, agent: &str, proof: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, result, reason, proof) VALUES ('{task}', '{agent}', 'close', 'done', 'By hand', '{proof}')"
    )
}

// a task of the owner is born parked and held by the owner of the house; any other way of being born is refused, with
// the rule of its own kind of task, and an ordinary task still has to be born open and held by nobody.
#[test]
fn a_task_of_the_owner_is_born_parked_and_held_by_the_owner() -> TestResult {
    let (_temp, conn) = ready()?;
    let born = |id: &str, tail: &str| {
        format!(
            "INSERT INTO task (id, drawer, title, why, created_by, for_owner, state, holder) VALUES ('{id}', 'home', 'Born {id}', 'x', 'bo', {tail})"
        )
    };
    refused(&conn, &born("home-oaaa", "1, 'open', NULL"), BORN);
    refused(&conn, &born("home-oaab", "1, 'parked', 'bo'"), BORN);
    refused(&conn, &born("home-oaac", "1, 'active', 'pat'"), BORN);
    refused(&conn, &born("home-oaad", "1, 'parked', NULL"), BORN);
    refused(&conn, &born("home-oaae", "0, 'parked', 'pat'"), BORN_OPEN);
    conn.execute_batch(&born("home-oaaf", "1, 'parked', 'pat'"))?;
    assert_eq!(state(&conn, "home-oaaf")?, "parked pat");
    conn.execute_batch(&task("home-oaag", "An ordinary one", "bo"))?;
    assert_eq!(state(&conn, "home-oaag")?, "open -");
    Ok(())
}

// the first loose parking note of a task of the owner, from the one who opened it, is allowed; no other loose parking
// note is, in that task or in an ordinary one.
#[test]
fn only_the_first_note_of_a_task_of_the_owner_parks_it_loose() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by, for_owner, state, holder) VALUES ('home-oaaa', 'home', 'Ask', 'x', 'bo', 1, 'parked', 'pat')",
    )?;
    conn.execute_batch(&task("home-oaab", "An ordinary one", "bo"))?;
    let note = |task: &str, author: &str| {
        format!(
            "INSERT INTO task_note (task, author, text, parking) VALUES ('{task}', '{author}', 'waiting for the owner', 1)"
        )
    };
    refused(&conn, &note("home-oaaa", "ana"), PARKING);
    refused(&conn, &note("home-oaab", "bo"), PARKING);
    conn.execute_batch(&note("home-oaaa", "bo"))?;
    refused(&conn, &note("home-oaaa", "bo"), PARKING);
    Ok(())
}

// nobody but the owner takes or parks a task of the owner, and the closing is not held back by who holds it.
#[test]
fn nobody_takes_a_task_of_the_owner_but_the_owner() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    refused(&conn, &step("home-oaaa", "bo", "take"), HELD);
    refused(&conn, &step("home-oaaa", "ana", "take"), HELD);
    conn.execute_batch(&step("home-oaaa", "pat", "take"))?;
    assert_eq!(state(&conn, "home-oaaa")?, "active pat");
    refused(&conn, &park("home-oaaa", "bo", "Mine now"), HELD);
    conn.execute_batch(&park("home-oaaa", "pat", "Back to the pile"))?;
    assert_eq!(state(&conn, "home-oaaa")?, "parked pat");
    Ok(())
}

// closing a task of the owner needs, as its proof, a decision of the task saved by whoever closes it; the owner
// abandons his own without one; the task stays held by the owner and marked.
#[test]
fn a_task_of_the_owner_closes_only_with_a_decision_of_the_one_who_closes() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    owner_task(&conn, "home-oaab", "bo")?;
    let own = decide(&conn, "home-oaaa", "bo", "Looks acceptable")?;
    let other_agent = decide(&conn, "home-oaaa", "ana", "Owner nod")?;
    let other_task = decide(&conn, "home-oaab", "bo", "Footer fine")?;
    conn.execute_batch(
        "INSERT INTO memory (drawer, task, kind, title, body, owner) VALUES ('home', 'home-oaaa', 'lesson', 'A lesson', 'Loads in seconds', 'bo')",
    )?;
    let lesson: String = scalar(&conn, "SELECT max(id) FROM memory")?;
    for proof in [
        "commit abc1234".to_owned(),
        format!("memory #{lesson}"),
        format!("memory #{other_task}"),
        format!("memory #{other_agent}"),
        "memory #99999".to_owned(),
        "memory #1x".to_owned(),
    ] {
        refused(&conn, &close_with("home-oaaa", "bo", &proof), CLOSE);
    }
    refused(
        &conn,
        &close_with("home-oaaa", "pat", "commit abc1234"),
        CLOSE,
    );
    refused(&conn, &abandon("home-oaaa", "bo", "No"), CLOSE);
    refused(&conn, &abandon("home-oaaa", "ana", "No"), CLOSE);
    assert_eq!(state(&conn, "home-oaaa")?, "parked pat");
    conn.execute_batch(&close_with("home-oaaa", "bo", &format!("memory #{own}")))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT state || ' ' || result || ' ' || holder || ' ' || for_owner FROM task WHERE id = 'home-oaaa'"
        )?,
        "closed done pat 1"
    );
    // the owner abandons without a phrase and keeps holding it
    conn.execute_batch(&abandon("home-oaab", "pat", "Not needed"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT state || ' ' || result || ' ' || holder || ' ' || for_owner FROM task WHERE id = 'home-oaab'"
        )?,
        "closed abandoned pat 1"
    );
    // the owner who closes as done still needs the decision of his own
    owner_task(&conn, "home-oaac", "bo")?;
    refused(&conn, &finish("home-oaac", "pat", "Seen"), CLOSE);
    let mine = decide(&conn, "home-oaac", "pat", "Seen and fine")?;
    conn.execute_batch(&close_with("home-oaac", "pat", &format!("memory #{mine}")))?;
    assert_eq!(state(&conn, "home-oaac")?, "closed pat");
    Ok(())
}

// an ordinary task closes as before: the one who holds it closes it and its holder becomes the one who closed it.
#[test]
fn an_ordinary_task_still_closes_and_changes_its_holder() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "An ordinary one", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "bo", "take"))?;
    refused(
        &conn,
        &abandon("home-aaaa", "ana", "Not mine"),
        "the task is held by bo",
    );
    conn.execute_batch(&abandon("home-aaaa", "bo", "Done with it"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "closed bo");
    Ok(())
}

// only the one who closed a task of the owner reopens it, whoever holds it; it comes back parked, held by the owner
// and marked; the owner reopens what he closed himself; the rules of the reason and of the twin read the same closer.
#[test]
fn a_task_of_the_owner_is_reopened_by_the_one_who_closed_it() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    owner_task(&conn, "home-oaab", "bo")?;
    let own = decide(&conn, "home-oaaa", "bo", "Looks acceptable")?;
    conn.execute_batch(&close_with("home-oaaa", "bo", &format!("memory #{own}")))?;
    conn.execute_batch(&abandon("home-oaab", "pat", "Not needed"))?;
    refused(
        &conn,
        &reopen("home-oaaa", "ana", "Not the closer"),
        &format!("{CLOSER}bo"),
    );
    refused(
        &conn,
        &reopen("home-oaaa", "pat", "He holds it"),
        &format!("{CLOSER}bo"),
    );
    refused(
        &conn,
        &reopen("home-oaab", "bo", "Not the closer"),
        &format!("{CLOSER}pat"),
    );
    refused(
        &conn,
        &reopen("home-oaaa", "bo", "   "),
        "a reason is required to reopen a task",
    );
    conn.execute_batch(&reopen("home-oaaa", "bo", "I changed my mind"))?;
    assert_eq!(state(&conn, "home-oaaa")?, "parked pat");
    assert_eq!(
        scalar(&conn, "SELECT for_owner FROM task WHERE id = 'home-oaaa'")?,
        "1"
    );
    conn.execute_batch(&reopen("home-oaab", "pat", "I was wrong"))?;
    assert_eq!(state(&conn, "home-oaab")?, "parked pat");
    // a live task with the same title stops the reopening, found through the same closer
    owner_task(&conn, "home-oaac", "bo")?;
    conn.execute_batch(&abandon("home-oaac", "pat", "Not needed"))?;
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by, for_owner, state, holder) SELECT 'home-oaad', drawer, title, why, created_by, 1, 'parked', 'pat' FROM task WHERE id = 'home-oaac'",
    )?;
    refused(
        &conn,
        &reopen("home-oaac", "pat", "Again"),
        "the same task is already alive: home-oaad",
    );
    // the same stop when the closer is not the one who holds it: bo closed it and the owner holds it
    owner_task(&conn, "home-oaae", "bo")?;
    let nod = decide(&conn, "home-oaae", "bo", "Fine by him")?;
    conn.execute_batch(&close_with("home-oaae", "bo", &format!("memory #{nod}")))?;
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by, for_owner, state, holder) SELECT 'home-oaaf', drawer, title, why, created_by, 1, 'parked', 'pat' FROM task WHERE id = 'home-oaae'",
    )?;
    refused(
        &conn,
        &reopen("home-oaae", "bo", "Again"),
        "the same task is already alive: home-oaaf",
    );
    Ok(())
}
