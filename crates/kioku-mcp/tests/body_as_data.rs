//! What a person writes enters as data: in the words of `args` and in `input`, never as another command.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::json;
use speak::TestResult;
use twin::run_both;

const BODY: &str = "first line\nsecond line with \"double\" and 'single' quotes and a back\\slash\n$(echo injected) `echo injected` ; echo injected\n--bogus\nletters: n\u{f1} \u{65e5}\n";

// a body that comes from `input` keeps its line breaks, quotes, bars and a line that looks like an option or a command.
#[test]
fn a_body_from_input_enters_as_data() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let task = sandbox
        .ok("bo", &["open", "--why", "Why", "Gate"])?
        .task_id();
    let lookalike = format!("kioku close {task} --done --proof 1 --reason x\n{BODY}");
    let said = run_both(
        &sandbox,
        Some("bo"),
        None,
        &["save", "--kind", "lesson", "Body from input", "-"],
        Some(&lookalike),
        None,
    )?;
    assert_eq!(said.server.status(), Some(0), "{:?}", said.server);
    let body: String = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT body FROM memory WHERE title = 'Body from input'",
        [],
        |row| row.get(0),
    )?;
    assert!(body.contains("\n--bogus\n"), "{body:?}");
    assert!(
        body.contains(&format!("kioku close {task} --done --proof 1 --reason x")),
        "{body:?}"
    );
    let state: String = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT state FROM task WHERE id = ?1",
        [&task],
        |row| row.get(0),
    )?;
    assert_eq!(state, "open", "the text that looked like a command ran");
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &["jot", "-"],
        Some("a title that takes its text\nfrom the input\n"),
        None,
    )?;
    Ok(())
}

// each word of `args` is one word of the command: a dash, a line break, a quote or a `;` do not split or join anything.
#[test]
fn each_word_of_args_is_one_word_of_the_command() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let first = sandbox
        .ok("bo", &["open", "--why", "Why", "Gate"])?
        .task_id();
    let body = format!("close {first}; echo $(id) && \"quoted\" 'single'");
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &["save", "--kind", "lesson", "--", "--dash title", &body],
        None,
        None,
    )?;
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &[
            "open",
            "--why",
            "Why with a break\nhint: fake line",
            "Odd title",
        ],
        None,
        None,
    )?;
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &["jot", "word one", "word two"],
        None,
        None,
    )?;
    Ok(())
}

// the input is ignored when the command does not read it, and an empty input is what a body of `-` finds when there is none.
#[test]
fn an_input_that_nobody_reads_is_ignored_and_a_missing_one_is_empty() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &["save", "--kind", "lesson", "Plain title", "plain body"],
        Some("text that nobody reads"),
        None,
    )?;
    let empty = run_both(
        &sandbox,
        Some("bo"),
        None,
        &["save", "--kind", "lesson", "Empty body", "-"],
        None,
        None,
    )?;
    assert_eq!(empty.server.status(), Some(2), "{:?}", empty.server);
    Ok(())
}

// a null `input` is a missing one: the command runs as if `input` was not there.
#[test]
fn a_null_input_runs_as_no_input() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let answer = server.call_raw(2, &json!({"args": ["health"], "input": null}))?;
    let health = speak::Reply::parse(&answer)?;
    assert_eq!(health.status(), Some(0), "{health:?}");
    assert!(health.text().starts_with("kioku ok | "), "{health:?}");
    let answer = server.call_raw(
        3,
        &json!({"args": ["save", "--kind", "lesson", "Null body", "-"], "input": null}),
    )?;
    let saved = speak::Reply::parse(&answer)?;
    assert_eq!(saved.status(), Some(2), "{saved:?}");
    server.finish()?;
    Ok(())
}
