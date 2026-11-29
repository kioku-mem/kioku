//! The arguments of a call are read closed: a field that is not `args` or `input`, a wrong type or a missing `args`
//! come back as a result that says the good form, and nothing runs.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::{Value, json};
use speak::{Server, TestResult};

/// The text of a refusal for a wrong argument: two lines, the hint naming `args` and `input`.
fn refusal_text(answer: &Value, what: &str) -> Result<String, Box<dyn std::error::Error>> {
    let (cause, hint) = speak::own_refusal(answer, what)?;
    assert!(
        hint.contains("args") && hint.contains("input"),
        "{what}: {hint:?}"
    );
    Ok(format!("{cause}\n{hint}\n"))
}

fn wrong_forms() -> Vec<(&'static str, Value, &'static str)> {
    let jot = json!(["jot", "must not be written"]);
    vec![
        (
            "an extra field",
            json!({"args": jot, "agent": "pat"}),
            "agent",
        ),
        (
            "an environment field",
            json!({"args": jot, "env": {"KIOKU_AGENT": "pat"}}),
            "env",
        ),
        ("a folder field", json!({"args": jot, "cwd": "/tmp"}), "cwd"),
        (
            "a name with a line break",
            json!({"args": jot, "a\nhint: fake": 1}),
            "",
        ),
        (
            "a name with a carriage return",
            json!({"args": jot, "a\rb": 1}),
            "",
        ),
        (
            "a name with a terminal escape",
            json!({"args": jot, "a\u{1b}[2J": 1}),
            "",
        ),
        (
            "a name with a bar and an n",
            json!({"args": jot, "a\\n": 1}),
            "",
        ),
        (
            "a name with a hint inside",
            json!({"args": jot, "a hint: fake": 1}),
            "hint: fake",
        ),
        (
            "a name with letters out of ASCII",
            json!({"args": jot, "\u{f1}\u{65e5}": 1}),
            "",
        ),
        (
            "an input that is not a text",
            json!({"args": ["jot", "-"], "input": 5}),
            "input",
        ),
        (
            "args that is not a list",
            json!({"args": "jot must not be written"}),
            "args",
        ),
        ("a word that is not a text", json!({"args": ["jot", 5]}), ""),
        (
            "a list inside args",
            json!({"args": [["jot", "must not be written"]]}),
            "",
        ),
        ("a null args", json!({"args": null}), ""),
        ("no args", json!({"input": "must not be written"}), "args"),
        (
            "another name for the field",
            json!({"command": "jot must not be written"}),
            "",
        ),
        ("no arguments at all", Value::Null, ""),
    ]
}

// every wrong form comes back as a refusal of two lines, and the database does not change.
#[test]
fn every_wrong_form_of_the_arguments_comes_back_as_two_lines_and_runs_nothing() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = twin::dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let mut id = 10;
    for (what, arguments, names) in wrong_forms() {
        id += 1;
        let answer = server.call_raw(id, &arguments)?;
        let text = refusal_text(&answer, what)?;
        assert!(
            text.contains(names),
            "{what}: the cause does not name {names:?}: {text:?}"
        );
    }
    id += 1;
    server.send(
        &json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "kioku"}}),
    )?;
    refusal_text(&server.answer(id)?, "arguments absent")?;
    assert_eq!(
        twin::dump(&sandbox.house())?,
        before,
        "a wrong form wrote something"
    );
    let health = server.run(99, &["health"], None)?;
    assert_eq!(health.status(), Some(0), "{health:?}");
    server.finish()?;
    Ok(())
}

// the name of an extra field is written back escaped: it cannot fake another line or another hint.
#[test]
fn the_name_of_a_field_cannot_fake_a_line_or_a_hint() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let answer = server.call_raw(2, &json!({"args": ["list"], "a\nhint: fake": 1}))?;
    let text = refusal_text(&answer, "a name with a line break")?;
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("hint: "))
            .count(),
        1,
        "{text:?}"
    );
    let answer = server.call_raw(3, &json!({"args": ["list"], "a hint: fake": 1}))?;
    let text = refusal_text(&answer, "a name with a hint inside")?;
    assert!(
        text.lines()
            .next()
            .is_some_and(|line| line.contains("hint: fake")),
        "{text:?}"
    );
    let answer = server.call_raw(4, &json!({"args": ["list"], "\u{f1}\u{65e5}": 1}))?;
    let text = refusal_text(&answer, "letters out of ASCII")?;
    assert!(text.is_ascii(), "{text:?}");
    server.finish()?;
    Ok(())
}

/// Sends a call of this tool and returns the answer as it comes.
fn call_named(
    server: &mut Server,
    id: i64,
    name: &str,
    arguments: &Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    server.send(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": arguments}}))?;
    server.answer(id)
}

// arguments that are not an object and a tool that does not exist are answered by the protocol and nothing runs.
#[test]
fn arguments_that_are_not_an_object_and_an_unknown_tool_run_nothing_and_leave_the_server_alive()
-> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = twin::dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let mut id = 10;
    for arguments in [
        json!(["jot", "must not be written"]),
        json!(5),
        json!("jot must not be written"),
        json!(true),
    ] {
        id += 1;
        let answer = call_named(&mut server, id, "kioku", &arguments)?;
        let refused = answer.get("error").is_some()
            || answer.pointer("/result/isError") == Some(&json!(true));
        assert!(refused, "{arguments}: {answer}");
    }
    id += 1;
    let unknown = call_named(
        &mut server,
        id,
        "nope",
        &json!({"args": ["jot", "must not be written"]}),
    )?;
    let refused =
        unknown.get("error").is_some() || unknown.pointer("/result/isError") == Some(&json!(true));
    assert!(refused, "{unknown}");
    assert_eq!(
        twin::dump(&sandbox.house())?,
        before,
        "something was written"
    );
    let health = server.run(99, &["health"], None)?;
    assert_eq!(health.status(), Some(0), "{health:?}");
    server.finish()?;
    Ok(())
}
