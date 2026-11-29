//! Several calls at once: they queue in the database as several terminals do, and no answer carries the answer of another.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::json;
use speak::{Reply, Server, TestResult};

// eight saves, a list and a health at once: all answer, all are kept, each answer names its own memory.
#[test]
fn eight_calls_at_once_all_answer_and_none_carries_the_answer_of_another() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    for index in 1..=8_i64 {
        let words = json!([
            "save",
            "--kind",
            "lesson",
            format!("Concurrent{index}"),
            format!("concurrent body number {index} with the word w{index}")
        ]);
        server.send(&Server::call_message(
            index.saturating_add(10),
            &json!({ "args": words }),
        ))?;
    }
    server.send(&Server::call_message(30, &json!({"args": ["list"]})))?;
    server.send(&Server::call_message(31, &json!({"args": ["health"]})))?;
    let connection = rusqlite::Connection::open(sandbox.database())?;
    let mut numbers = Vec::new();
    for index in 1..=8_i64 {
        let reply = Reply::parse(&server.answer(index.saturating_add(10))?)?;
        assert_eq!(reply.status(), Some(0), "{reply:?}");
        let number: i64 = reply
            .text()
            .strip_prefix("saved #")
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|digits| digits.parse().ok())
            .ok_or_else(|| {
                format!("the answer {index} does not say it saved a memory: {reply:?}")
            })?;
        let title: String = connection.query_row(
            "SELECT title FROM memory WHERE rowid = ?1",
            [number],
            |row| row.get(0),
        )?;
        assert_eq!(
            title,
            format!("Concurrent{index}"),
            "the answer of the call {index} is the answer of another"
        );
        numbers.push(number);
    }
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 8);
    let list = Reply::parse(&server.answer(30)?)?;
    assert!(
        !list.text().starts_with("kioku ok | "),
        "the list got the answer of health: {list:?}"
    );
    let health = Reply::parse(&server.answer(31)?)?;
    assert!(health.text().starts_with("kioku ok | "), "{health:?}");
    let kept: i64 = connection.query_row(
        "SELECT count(*) FROM memory WHERE title LIKE 'Concurrent%'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(kept, 8);
    let check: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    server.finish()?;
    Ok(())
}
