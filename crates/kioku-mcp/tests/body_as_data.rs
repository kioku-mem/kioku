//! What a person writes enters as data: in the fields of a tool, in the words of the generic tool and in `input`, never
//! as another command.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::json;
use speak::TestResult;
use twin::{Call, run_both, run_twin};

const BODY: &str = "first line\nsecond line with \"double\" and 'single' quotes and a back\\slash\n$(echo injected) `echo injected` ; echo injected\n--bogus\nletters: n\u{f1} \u{65e5}\n";

// a body keeps its line breaks, quotes, bars and a line that looks like an option or a command.
#[test]
fn a_body_enters_as_data() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let task = sandbox
        .ok("bo", &["open", "--why", "Why", "Gate"])?
        .task_id();
    let lookalike = format!("kioku close {task} --done --proof 1 --reason x\n{BODY}");
    let save = Call::tool(
        "memory_save",
        json!({"kind": "lesson", "title": "Body from input", "body": lookalike}),
    );
    let words = ["save", "--kind", "lesson", "Body from input", "-"];
    let said = run_twin(
        &sandbox,
        (Some("bo"), None, None),
        (&words, Some(&lookalike)),
        &save,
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
    let text = "a hint with a break\n--bogus and $(echo injected)";
    let jot = Call::tool("memory_jot", json!({ "text": text }));
    run_twin(
        &sandbox,
        (Some("bo"), None, None),
        (&["jot", "--", text], None),
        &jot,
    )?;
    Ok(())
}

// each field is one word of the command and so is each word of the generic tool: a dash, a line break, a quote or a
// `;` do not split or join anything.
#[test]
fn each_field_and_each_word_is_one_word_of_the_command() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let first = sandbox
        .ok("bo", &["open", "--why", "Why", "Gate"])?
        .task_id();
    let body = format!("close {first}; echo $(id) && \"quoted\" 'single'");
    let save = Call::tool(
        "memory_save",
        json!({"kind": "lesson", "title": "--dash title", "body": body}),
    );
    let words = ["save", "--kind", "lesson", "--", "--dash title", &body];
    run_twin(&sandbox, (Some("bo"), None, None), (&words, None), &save)?;
    let why = "Why with a break\nhint: fake line";
    let open = Call::tool(
        "memory_open_task",
        json!({"title": "Odd title", "why": why}),
    );
    let words = ["open", "--why", why, "Odd title"];
    run_twin(&sandbox, (Some("bo"), None, None), (&words, None), &open)?;
    let two = ["describe", "--drawer", "home", "word one", "word two"];
    let split = run_both(&sandbox, Some("bo"), None, &two, None, None)?;
    assert_eq!(split.server.status(), Some(2), "{:?}", split.server);
    Ok(())
}

// the input is ignored when the command does not read it, and an empty input is what a text of `-` finds when there is
// none.
#[test]
fn an_input_that_nobody_reads_is_ignored_and_a_missing_one_is_empty() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &["health"],
        Some("text that nobody reads"),
        None,
    )?;
    let words = ["describe", "--drawer", "home", "-"];
    let empty = run_both(&sandbox, Some("pat"), None, &words, None, None)?;
    assert_eq!(empty.server.status(), Some(2), "{:?}", empty.server);
    Ok(())
}

// a null `input` is a missing one, and a null field is a field left out.
#[test]
fn a_null_input_runs_as_no_input() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("pat").start()?;
    server.handshake()?;
    let answer = server.call_raw(2, &json!({"words": ["health"], "input": null}))?;
    let health = speak::Reply::parse(&answer)?;
    assert_eq!(health.status(), Some(0), "{health:?}");
    assert!(health.text().starts_with("kioku ok | "), "{health:?}");
    let words = json!(["describe", "--drawer", "home", "-"]);
    let answer = server.call_raw(3, &json!({"words": words, "input": null}))?;
    let described = speak::Reply::parse(&answer)?;
    assert_eq!(described.status(), Some(2), "{described:?}");
    let fields = json!({"kind": "lesson", "title": "Null body", "body": null});
    let answer = server.tool_raw(4, "memory_save", &fields)?;
    let (cause, _) = speak::own_refusal(&answer, "a null body")?;
    assert!(cause.contains("body"), "{cause}");
    server.finish()?;
    Ok(())
}
