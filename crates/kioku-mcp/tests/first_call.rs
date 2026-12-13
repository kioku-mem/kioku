//! The first call works: a field with another name is read as the one the tool needs, the generic tool takes a whole
//! line and runs any command but `hook`, and the descriptions of save and search say when to search first.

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

/// A house with one memory of `bo`, number 1.
fn house_with_a_memory() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    sandbox.save("bo", "Gate hinge", "Oil the gate hinge twice a year.")?;
    Ok(sandbox)
}

/// Runs the call by the server and the words by the terminal on the same house, and checks that both ran and said and
/// left the same.
fn same_as(sandbox: &Sandbox, words: &[&str], input: Option<&str>, call: &Call) -> TestResult {
    let both = run_twin(sandbox, (Some("bo"), None, None), (words, input), call)?;
    assert_eq!(
        both.server.status(),
        Some(0),
        "{words:?}: {:?}",
        both.server
    );
    Ok(())
}

/// The description of one tool as the server lists it.
fn description(tool: &str) -> Result<String, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let tools = server.tools(2)?;
    server.finish()?;
    let found = tools
        .iter()
        .find(|listed| listed.get("name").and_then(Value::as_str) == Some(tool))
        .and_then(|listed| listed.get("description"))
        .and_then(Value::as_str)
        .ok_or("no such tool")?;
    Ok(found.to_owned())
}

// F2: a call with exactly one field its tool does not have, that leaves out exactly one required field, reads the one as
// the other, a number given for a text being its digits; any other wrong field stays a refusal that names the fields.
#[test]
fn f2_one_field_with_another_name_is_read_as_the_required_field_left_out() -> TestResult {
    let sandbox = house_with_a_memory()?;
    for arguments in [
        json!({"number": "1"}),
        json!({"id": "1"}),
        json!({"words": "1"}),
        json!({"number": 1}),
    ] {
        same_as(
            &sandbox,
            &["show", "--", "1"],
            None,
            &Call::tool("memory_show", arguments),
        )?;
    }
    let search = Call::tool("memory_search", json!({"query": "gate"}));
    same_as(&sandbox, &["search", "--", "gate"], None, &search)?;
    let body = "The fence wire is galvanised steel.";
    let save = Call::tool(
        "memory_save",
        json!({"kind": "knowledge", "title": "Fence wire", "text": body}),
    );
    let words = ["save", "--kind", "knowledge", "--", "Fence wire", "-"];
    same_as(&sandbox, &words, Some(body), &save)?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    for (id, tool, arguments, cause_has) in [
        (
            2,
            "memory_show",
            json!({"number": "1", "task": "x"}),
            "is not allowed",
        ),
        (
            3,
            "memory_show",
            json!({"what": "1", "number": "1"}),
            "number",
        ),
        (4, "memory_show", json!({"number": true}), "read as what"),
        (
            5,
            "memory_save",
            json!({"kind": "lesson", "text": "x"}),
            "text",
        ),
        (
            6,
            "memory_supersede",
            json!({"number": 1, "title": "t", "body": "b"}),
            "reason",
        ),
    ] {
        let answer = server.tool_raw(id, tool, &arguments)?;
        let (cause, hint) = own_refusal(&answer, tool)?;
        assert!(cause.contains(cause_has), "{arguments}: {cause}");
        assert!(hint.starts_with(&format!("hint: {tool} takes")), "{hint}");
    }
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused call wrote something"
    );
    Ok(())
}

// F3: `words` of the generic tool also takes one line, with or without the first word kioku, split as a shell splits it:
// spaces split, both quotes group, a backslash keeps the next letter, and nothing is expanded; a quote that does not close
// is a refusal that says so; with F2, the line in a field `command` runs.
#[test]
fn f3_words_as_one_line_is_split_as_a_shell_splits_it_and_expands_nothing() -> TestResult {
    let sandbox = house_with_a_memory()?;
    let line = r#"kioku search --limit 1 -- 'gate "x"' "y \"z\" 'w'" a\ b $HOME ~ `id` *"#;
    let words = [
        "search",
        "--limit",
        "1",
        "--",
        "gate \"x\"",
        "y \"z\" 'w'",
        "a b",
        "$HOME",
        "~",
        "`id`",
        "*",
    ];
    let call = Call::tool("memory_command", json!({ "words": line }));
    same_as(&sandbox, &words, None, &call)?;
    let plain = Call::tool("memory_command", json!({"words": "search  gate\thinge"}));
    same_as(&sandbox, &["search", "gate", "hinge"], None, &plain)?;
    let command = Call::tool("memory_command", json!({"command": "kioku show 1"}));
    same_as(&sandbox, &["show", "1"], None, &command)?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    for (id, open) in [(2, "jot 'not closed"), (3, "jot \"not closed")] {
        let answer = server.tool_raw(id, "memory_command", &json!({ "words": open }))?;
        let (cause, _) = own_refusal(&answer, open)?;
        assert!(
            cause.contains("quote") && cause.contains("does not close"),
            "{cause}"
        );
    }
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused line wrote something"
    );
    Ok(())
}

// F4: the generic tool runs any command but `hook`, the ones that have a tool of their own included, with the same session
// as the named tools; `hook` stays refused as a list and as a line; its description no longer speaks of a refusal.
#[test]
fn f4_the_generic_tool_runs_any_command_but_hook() -> TestResult {
    let sandbox = house_with_a_memory()?;
    let search = ["search", "--limit", "1", "gate"];
    same_as(&sandbox, &search, None, &Call::words(&search, None))?;
    let save = [
        "save",
        "--kind",
        "lesson",
        "--",
        "Fence post",
        "Set the post deep.",
    ];
    same_as(&sandbox, &save, None, &Call::words(&save, None))?;
    let agree = ["session", "agree", "steps", "Work in small steps"];
    same_as(&sandbox, &agree, None, &Call::words(&agree, None))?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let note = json!({"do": "pending", "key": "paint", "text": "Check the paint"});
    let noted = server.call(2, "memory_session", &note)?;
    let session = noted
        .text()
        .rsplit("| session ")
        .next()
        .map_or("", str::trim)
        .to_owned();
    assert!(session.starts_with("mcp-"), "{noted:?}");
    let shown = server.call(3, "memory_command", &json!({"words": "session show"}))?;
    assert!(
        shown.text().starts_with(&format!("session {session}"))
            && shown.text().contains("Check the paint"),
        "{shown:?}"
    );
    server.finish()?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    for (id, words) in [
        (2, json!(["hook", "claude-code", "stop"])),
        (3, json!("kioku hook claude-code stop")),
        (4, json!("-- hook claude-code stop")),
    ] {
        let answer = server.tool_raw(id, "memory_command", &json!({ "words": words }))?;
        let (cause, _) = own_refusal(&answer, "hook")?;
        assert!(cause.contains("hook"), "{cause}");
    }
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused hook wrote something"
    );
    let said = description("memory_command")?;
    assert!(
        !said.to_lowercase().contains("refus") && said.contains("hint"),
        "{said}"
    );
    Ok(())
}

// F6: the description of memory_save says what its door stops, nearly the same words, and what passes, the same in
// other words, so that memory_search goes first when the matter may already be kept.
#[test]
fn f6_the_description_of_save_says_what_its_door_does_not_stop() -> TestResult {
    let said = description("memory_save")?;
    assert!(said.contains("nearly the same words"), "{said}");
    let after = said.split("other words").nth(1).ok_or("no other words")?;
    assert!(after.contains("memory_search"), "{said}");
    Ok(())
}

// F8: the description of memory_search says, in its first sentence or right after it, that a name the model does not
// know is a moment to call it, and the server instructions say it in the line of memory_search.
#[test]
fn f8_a_name_the_model_does_not_know_is_a_moment_to_search() -> TestResult {
    let said = description("memory_search")?;
    let first_two: Vec<&str> = said.splitn(3, ". ").take(2).collect();
    let first_two = first_two.join(". ");
    assert!(
        first_two.contains("name") && first_two.contains("not know"),
        "{said}"
    );
    let sandbox = Sandbox::new()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    let opening = server.handshake()?;
    server.finish()?;
    let instructions = opening
        .get("instructions")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let line = instructions
        .split("\n- ")
        .find(|item| item.starts_with("Reading:"))
        .ok_or("no line for reading")?;
    assert!(line.contains("not know"), "{line}");
    Ok(())
}
