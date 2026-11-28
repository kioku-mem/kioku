//! The rules that guard a new step of a task answer in the order they always had when one step breaks several of
//! them at once. The migration of the sessions makes two of them again, and with them every rule of the same moment
//! that came after the first one, so that the order between all of them stays; the rule about the form of a session
//! goes last, so it answers first.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, ready, refused, scalar, task};

/// The rules of a step that are checked before it is written, from the oldest to the newest, as the pieces before the
/// sessions left them, and the rule of the form of a session at the end.
const BEFORE_INSERT: [&str; 21] = [
    "task_step_known_task",
    "task_step_known_agent",
    "task_step_not_by_a_worker",
    "task_step_personal_needs_permission",
    "task_step_closed_only_reopens",
    "task_step_held_by_other",
    "task_step_already_active",
    "task_step_park_needs_active",
    "task_step_park_needs_a_note",
    "task_step_close_needs_a_result",
    "task_step_close_needs_a_reason",
    "task_step_close_needs_a_proof",
    "task_step_done_needs_closed_children",
    "task_step_children_to_only_abandoned",
    "task_step_children_to_a_place",
    "task_step_reopen_needs_closed",
    "task_step_reopen_by_the_closer",
    "task_step_reopen_needs_a_reason",
    "task_step_one_active",
    "task_step_reopen_no_twin",
    "task_step_session_has_a_form",
];

// the rules keep the order they had; the ones other pieces add may come in between or after, and the rule of the
// session is the newest of the ones there are.
#[test]
fn the_rules_of_a_step_keep_their_order_and_the_session_one_is_the_newest() -> TestResult {
    let (_temp, conn) = ready()?;
    let found = scalar(
        &conn,
        "SELECT group_concat(name, ',') FROM (SELECT name FROM sqlite_schema \
         WHERE type = 'trigger' AND tbl_name = 'task_step' AND sql LIKE '%BEFORE INSERT ON task_step%' ORDER BY rowid)",
    )?;
    let ours: Vec<&str> = found
        .split(',')
        .filter(|name| BEFORE_INSERT.contains(name))
        .collect();
    assert_eq!(ours, BEFORE_INSERT);
    assert_eq!(
        found.rsplit(',').next(),
        Some("task_step_session_has_a_form")
    );
    Ok(())
}

// a step that breaks the form of its session and a rule that was already there answers with the form, which is newer.
#[test]
fn the_form_of_a_session_answers_before_an_older_rule() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action, session) VALUES ('home-aaaa', 'nobody', 'take', 'a b')",
        "a session is 1 to 128 letters, digits, - and _",
    );
    Ok(())
}

// a worker that closes a task with no result breaks two rules; the one made again answers, as it did before, because
// it is newer than the rule about workers.
#[test]
fn a_rule_made_again_still_answers_before_an_older_one() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'wil', 'close')",
        "a task is closed as done or abandoned",
    );
    Ok(())
}

// the other rules that were made again still say what they said: a take of a task that is already active by the
// same session, a park with no note, and a reopen of a task that is not closed.
#[test]
fn the_rules_made_again_still_say_what_they_said() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Resting')",
        "only an active task can be parked",
    );
    conn.execute_batch(
        "INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take')",
    )?;
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'park')",
        "a parking note is required",
    );
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action, reason) VALUES ('home-bbbb', 'ana', 'reopen', 'Again')",
        "only a closed task can be reopened",
    );
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take')",
        "the task is already active",
    );
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action) VALUES ('home-bbbb', 'ana', 'take')",
        "the agent already holds an active task in this drawer: home-aaaa",
    );
    Ok(())
}
