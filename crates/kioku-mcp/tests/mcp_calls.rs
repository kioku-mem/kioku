//! How a call of a named tool is refused or answered: a wrong field, a call without a caller, a command that has its own
//! tool asked of the generic one, and a stop that asks; and the section of the server in the README.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::{Value, json};
use speak::{TestResult, own_refusal};
use twin::{Call, dump, run_twin};

/// A good call of each tool, for the checks that must refuse it before it runs.
fn good_calls() -> Vec<(&'static str, Value)> {
    vec![
        ("memory_brief", json!({})),
        ("memory_search", json!({"words": "gate"})),
        ("memory_show", json!({"what": "1"})),
        ("memory_thing", json!({"name": "gate"})),
        (
            "memory_save",
            json!({"kind": "lesson", "title": "t", "body": "b"}),
        ),
        (
            "memory_supersede",
            json!({"number": 1, "reason": "r", "title": "t", "body": "b"}),
        ),
        ("memory_jot", json!({"text": "x"})),
        ("memory_open_task", json!({"title": "t", "why": "w"})),
        ("memory_take_task", json!({"task": "home-0000"})),
        (
            "memory_note_task",
            json!({"task": "home-0000", "text": "x"}),
        ),
        (
            "memory_park_task",
            json!({"task": "home-0000", "note": "x"}),
        ),
        (
            "memory_close_task",
            json!({"task": "home-0000", "outcome": "abandoned", "reason": "r"}),
        ),
        (
            "memory_session",
            json!({"do": "agree", "key": "k", "text": "x"}),
        ),
        ("memory_close_session", json!({})),
        ("memory_command", json!({"words": ["list"]})),
    ]
}

// M4: a field the tool does not have, a value outside its list, a field of the wrong type and a required field left out
// each answer two lines, the second naming the fields of that tool, and nothing runs.
#[test]
fn m4_a_wrong_field_answers_two_lines_that_name_the_fields_of_the_tool() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    for (id, tool, arguments, cause_has, hint_has) in [
        (
            2,
            "memory_search",
            json!({"palabras": "gate"}),
            "palabras",
            vec!["words", "drawer", "task", "limit"],
        ),
        (
            3,
            "memory_close_task",
            json!({"task": "home-0000", "outcome": "finished", "reason": "r"}),
            "abandoned",
            vec!["task", "outcome", "reason", "proof", "close_children"],
        ),
        (
            4,
            "memory_save",
            json!({"kind": "lesson", "title": "t", "body": "b", "things": "gate"}),
            "things",
            vec!["kind", "title", "body", "things", "new"],
        ),
        (
            5,
            "memory_search",
            json!({"words": "gate", "limit": "many"}),
            "limit",
            vec!["words"],
        ),
        (
            6,
            "memory_save",
            json!({"kind": "lesson", "title": "t"}),
            "body",
            vec!["kind", "title", "body"],
        ),
        (
            7,
            "memory_supersede",
            json!({"number": 1, "reason": "r", "title": "t", "body": "b", "merge": ["x"]}),
            "merge",
            vec!["number", "merge"],
        ),
    ] {
        let answer = server.tool_raw(id, tool, &arguments)?;
        let (cause, hint) = own_refusal(&answer, tool)?;
        assert!(cause.contains(cause_has), "{tool}: {cause}");
        assert!(hint.contains(tool), "{tool}: {hint}");
        for field in hint_has {
            assert!(hint.contains(field), "{tool}: {hint}");
        }
    }
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused call wrote something"
    );
    Ok(())
}

// M5: without a caller no tool runs, each refusal names KIOKU_AGENT and says who sets it; with a caller, `hook` stays
// refused by the generic tool.
#[test]
fn m5_without_a_caller_no_tool_runs_and_hook_stays_refused() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().start()?;
    server.handshake()?;
    for (index, (tool, arguments)) in good_calls().into_iter().enumerate() {
        let answer = server.tool_raw(i64::try_from(index)?.saturating_add(10), tool, &arguments)?;
        let (cause, hint) = own_refusal(&answer, tool)?;
        assert!(
            cause.contains("KIOKU_AGENT") && hint.contains("launch"),
            "{tool}: {cause} {hint}"
        );
    }
    server.finish()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let hook = server.tool_raw(
        2,
        "memory_command",
        &json!({"words": ["hook", "claude-code", "stop"]}),
    )?;
    let (cause, _) = own_refusal(&hook, "hook")?;
    assert!(cause.contains("hook"), "{cause}");
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused call wrote something"
    );
    Ok(())
}

// M9: the generic tool runs nothing for a command of the table and names the tool that runs it; a command with no tool
// of its own runs.
#[test]
fn m9_the_generic_tool_names_the_tool_of_a_command_that_has_one() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").session("s1").start()?;
    server.handshake()?;
    for (id, words, tool) in [
        (2, json!(["search", "gate"]), "memory_search"),
        (
            3,
            json!(["save", "--kind", "lesson", "--", "t", "b"]),
            "memory_save",
        ),
        (4, json!(["--", "jot", "x"]), "memory_jot"),
        (5, json!(["open", "--why", "w", "t"]), "memory_open_task"),
        (6, json!(["session", "agree", "k", "x"]), "memory_session"),
        (7, json!(["session", "close"]), "memory_close_session"),
    ] {
        let answer = server.tool_raw(id, "memory_command", &json!({ "words": words }))?;
        let (cause, _) = own_refusal(&answer, tool)?;
        let first = words
            .pointer("/0")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let command = if first == "--" { "jot" } else { first };
        assert!(
            cause.contains(&format!("{command} has its own tool: {tool}")),
            "{cause}"
        );
    }
    let list = server.call(
        8,
        "memory_command",
        &json!({"words": ["list", "--drawers"]}),
    )?;
    assert_eq!(list.status(), Some(0), "{list:?}");
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused call wrote something"
    );
    Ok(())
}

// M9: the generic tool runs a command of the table when one of its options has no field in its tool, and answers what
// the terminal answers; when every option has a field it runs nothing and names the tool. An option is a word that
// begins with `--` before the first lone `--`, what comes after is data, and `--limit=3` counts as `--limit`.
#[test]
fn m9_the_generic_tool_runs_what_the_named_tool_cannot_say() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let task = sandbox
        .ok("bo", &["open", "--why", "The gate sags", "Mend the gate"])?
        .task_id();
    let close = [
        "close",
        task.as_str(),
        "--done",
        "--reason",
        "x",
        "--keep-all",
    ];
    let skipped = ["--", "search", "--all", "gate"];
    for words in [&["search", "--all", "gate"][..], &skipped[..], &close[..]] {
        let both = run_twin(
            &sandbox,
            (Some("bo"), None, None),
            (words, None),
            &Call::words(words, None),
        )?;
        assert!(
            !both.server.text().starts_with("kioku-mcp:"),
            "{words:?}: {:?}",
            both.server
        );
    }
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").session("s1").start()?;
    server.handshake()?;
    for (id, words, tool) in [
        (
            2,
            json!(["search", "--limit", "1", "gate"]),
            "memory_search",
        ),
        (3, json!(["search", "--", "--all", "gate"]), "memory_search"),
        (4, json!(["search", "--limit=3", "gate"]), "memory_search"),
        (
            5,
            json!(["save", "--kind", "knowledge", "t", "b"]),
            "memory_save",
        ),
        (6, json!(["thing", "gate", "--all"]), "memory_thing"),
        (
            7,
            json!(["--", "close", "x", "--done", "--reason", "r"]),
            "memory_close_task",
        ),
    ] {
        let answer = server.tool_raw(id, "memory_command", &json!({ "words": words }))?;
        let (cause, hint) = own_refusal(&answer, tool)?;
        assert!(
            cause.ends_with(&format!("has its own tool: {tool}")),
            "{cause}"
        );
        // the hint says both things the generic tool is for, so that the next call is not a guess.
        assert!(
            hint.contains("an option that the tool of a command has no field for"),
            "{hint}"
        );
    }
    let hook = server.tool_raw(
        8,
        "memory_command",
        &json!({"words": ["hook", "claude-code", "stop", "--keep-all"]}),
    )?;
    let (cause, _) = own_refusal(&hook, "hook")?;
    assert!(cause.contains("hook"), "{cause}");
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused call wrote something"
    );
    Ok(())
}

// M10: what a command answers reaches the model as the terminal says it: the stop of save (status 4) is the text of the
// stop, the error mark and the block `exit status 4`; the ticket it prints, given in `new`, saves.
#[test]
fn m10_the_stop_of_save_keeps_its_shape() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let body =
        "Oil the gate hinge twice a year with thin oil, at the start of spring and of autumn.";
    sandbox.save("bo", "Gate hinge oil", body)?;
    let call = Call::tool(
        "memory_save",
        json!({"kind": "lesson", "title": "Gate hinge oil", "body": body}),
    );
    let words = ["save", "--kind", "lesson", "--", "Gate hinge oil", "-"];
    let stop = run_twin(
        &sandbox,
        (Some("bo"), None, None),
        (&words, Some(body)),
        &call,
    )?;
    assert_eq!(stop.server.status(), Some(4), "{:?}", stop.server);
    assert!(stop.server.text().contains("--new "), "{:?}", stop.server);
    let ticket = stop
        .server
        .text()
        .split("--new ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or_default()
        .to_owned();
    let again = Call::tool(
        "memory_save",
        json!({"kind": "lesson", "title": "Gate hinge oil", "body": body, "new": ticket}),
    );
    let words = [
        "save",
        "--kind",
        "lesson",
        "--new",
        &ticket,
        "--",
        "Gate hinge oil",
        "-",
    ];
    let saved = run_twin(
        &sandbox,
        (Some("bo"), None, None),
        (&words, Some(body)),
        &again,
    )?;
    assert_eq!(saved.server.status(), Some(0), "{:?}", saved.server);
    assert!(
        saved.server.text().starts_with("saved #"),
        "{:?}",
        saved.server
    );
    Ok(())
}

// M6: the section of the server in the README names every tool the server lists, and no longer the one tool of before.
#[test]
fn m6_the_readme_section_of_the_server_names_every_tool() -> TestResult {
    let readme = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md"),
    )?;
    let start = readme
        .find("## The server for assistants")
        .ok_or("no section")?;
    let rest = readme.get(start..).unwrap_or_default();
    let end = rest
        .get(3..)
        .and_then(|tail| tail.find("\n## "))
        .unwrap_or(rest.len());
    let section = rest.get(..end.saturating_add(3)).unwrap_or(rest);
    let sandbox = Sandbox::new()?;
    let mut server = sandbox.launch().start()?;
    server.handshake()?;
    for tool in server.tools(2)? {
        let name = tool.get("name").and_then(Value::as_str).unwrap_or_default();
        assert!(section.contains(&format!("| `{name}` |")), "{name}");
    }
    server.finish()?;
    assert!(
        !section.contains("It has one tool"),
        "the section still says one tool"
    );
    Ok(())
}
