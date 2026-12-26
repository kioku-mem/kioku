//! `archived` of `memory_search` and `relay` of `memory_take_task`: true gives the option of the command, false and
//! nothing are the call of before, and what `memory_save` says of where the progress of a task goes.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::{Value, json};
use speak::TestResult;
use std::error::Error;
use twin::{Both, Call, run_twin};

/// The words by the terminal and the tool by the server, as `bo` in the session `now`: both say and leave the same.
fn twin(
    sandbox: &Sandbox,
    args: &[&str],
    tool: &str,
    fields: Value,
) -> Result<Both, Box<dyn Error>> {
    run_twin(
        sandbox,
        (Some("bo"), None, Some("now")),
        (args, None),
        &Call::tool(tool, fields),
    )
}

fn tool(name: &str) -> Result<Value, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let tools = server.tools(2)?;
    server.finish()?;
    tools
        .into_iter()
        .find(|tool| tool.get("name").and_then(Value::as_str) == Some(name))
        .ok_or_else(|| format!("no tool {name}").into())
}

fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or("")
}

// what the closing of a task archived is found only when it is asked for.
#[test]
fn archived_looks_for_what_the_closed_tasks_left() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let id = sandbox
        .ok("bo", &["open", "--why", "It sags", "Mend the trellis"])?
        .task_id();
    sandbox.ok(
        "bo",
        &[
            "save",
            "--kind",
            "task",
            "--task",
            &id,
            "--",
            "Trellis half done",
            "Two slats left",
        ],
    )?;
    sandbox.ok(
        "bo",
        &["close", &id, "--abandoned", "--reason", "It was sold"],
    )?;
    for (args, fields, found) in [
        (
            &["search", "--archived", "--", "slats"][..],
            json!({"words": "slats", "archived": true}),
            true,
        ),
        (
            &["search", "--", "slats"],
            json!({"words": "slats", "archived": false}),
            false,
        ),
        (
            &["search", "--", "slats"],
            json!({"words": "slats", "archived": null}),
            false,
        ),
        (&["search", "--", "slats"], json!({"words": "slats"}), false),
    ] {
        let both = twin(&sandbox, args, "memory_search", fields.clone())?;
        assert_eq!(
            both.terminal.stdout.contains("Trellis half done"),
            found,
            "{fields}"
        );
    }
    Ok(())
}

// a task that another live session of the same agent holds is refused, and taken over when the call says so.
#[test]
fn relay_takes_over_the_task_of_another_session() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let id = sandbox
        .ok("bo", &["open", "--why", "It sags", "Mend the trellis"])?
        .task_id();
    let before = sandbox
        .kioku(&["take", &id])
        .agent("bo")
        .session("before")
        .run()?;
    assert_eq!(before.code, 0, "{before:?}");
    for (args, fields, code) in [
        (&["take", &id][..], json!({"task": id}), 1),
        (&["take", &id], json!({"task": id, "relay": false}), 1),
        (
            &["take", "--relay", &id],
            json!({"task": id, "relay": true}),
            0,
        ),
        (&["take", &id], json!({"task": id}), 0),
    ] {
        let both = twin(&sandbox, args, "memory_take_task", fields.clone())?;
        assert_eq!(both.terminal.code, code, "{fields}: {:?}", both.terminal);
    }
    Ok(())
}

// both fields are true or false and may be left out.
#[test]
fn the_new_fields_are_not_needed() -> TestResult {
    for (name, field, needed) in [
        ("memory_search", "archived", json!(["words"])),
        ("memory_take_task", "relay", json!(["task"])),
    ] {
        let tool = tool(name)?;
        let schema = tool.get("inputSchema").ok_or("no schema")?;
        assert_eq!(schema.get("required"), Some(&needed), "{name}");
        assert!(
            schema.pointer(&format!("/properties/{field}")).is_some(),
            "{name}: {schema}"
        );
    }
    Ok(())
}

// the progress of a task and a clue have their own tools, and a memory of the kind task lasts as long as the task.
#[test]
fn save_says_where_the_progress_and_the_clues_go() -> TestResult {
    let save = tool("memory_save")?;
    let said = text(&save, "/description");
    assert!(
        said.contains("memory_note_task") && said.contains("memory_jot"),
        "{said}"
    );
    let kind = text(&save, "/inputSchema/properties/kind/description");
    assert!(kind.contains("archived when the task is closed"), "{kind}");
    Ok(())
}
