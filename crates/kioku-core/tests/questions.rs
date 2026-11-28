//! What the database refuses and records by itself when a question is written about a quiet task.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, ready, refused, scalar, task};

const TEXT: &str = "quiet for a while: is this task dead? close it or leave a note";

fn ask(agent: &str, task: &str) -> String {
    format!(
        "INSERT INTO event (agent, action, task, detail) VALUES ('{agent}', 'asked', '{task}', '{TEXT}')"
    )
}

// a question with the text of the program, dated by the database, by an agent that may write, is kept in the
// history of the task.
#[test]
fn a_question_with_the_text_of_the_program_is_kept() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&ask("bo", "home-aaaa"))?;
    let kept = scalar(
        &conn,
        "SELECT agent || '|' || task || '|' || detail FROM event WHERE action = 'asked'",
    )?;
    assert_eq!(kept, format!("bo|home-aaaa|{TEXT}"));
    Ok(())
}

// the text is the one of the program, always the same.
#[test]
fn a_question_has_only_the_text_of_the_program() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    refused(
        &conn,
        "INSERT INTO event (agent, action, task, detail) VALUES ('bo', 'asked', 'home-aaaa', 'free text')",
        "kioku idle",
    );
    refused(
        &conn,
        "INSERT INTO event (agent, action, task) VALUES ('bo', 'asked', 'home-aaaa')",
        "kioku idle",
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "0"
    );
    Ok(())
}

// the date is the one of the database, not one an agent writes.
#[test]
fn the_date_of_a_question_is_the_one_of_the_database() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    refused(
        &conn,
        &format!(
            "INSERT INTO event (at, agent, action, task, detail) VALUES ('2020-01-01T00:00:00.000Z', 'bo', 'asked', 'home-aaaa', '{TEXT}')"
        ),
        "date",
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "0"
    );
    Ok(())
}

// a worker only looks.
#[test]
fn a_worker_does_not_ask() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    refused(&conn, &ask("wil", "home-aaaa"), "worker");
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "0"
    );
    Ok(())
}

// about a task of the personal drawer asks only who may write there.
#[test]
fn only_who_may_write_in_the_personal_drawer_asks_about_its_tasks() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("personal-aaaa", "Private chore", "kai"))?;
    refused(&conn, &ask("bo", "personal-aaaa"), "personal");
    conn.execute_batch(&ask("kai", "personal-aaaa"))?;
    conn.execute_batch(&ask("pat", "personal-aaaa"))?;
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "2"
    );
    Ok(())
}

// a question is about a task: without one, the event is not kept.
#[test]
fn a_question_names_its_task() -> TestResult {
    let (_temp, conn) = ready()?;
    refused(
        &conn,
        &format!("INSERT INTO event (agent, action, detail) VALUES ('bo', 'asked', '{TEXT}')"),
        "event_task_is_named",
    );
    Ok(())
}
