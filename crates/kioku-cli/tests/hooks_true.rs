//! The hooks, few and true: a call to a tool of the server named after an order is that order.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use serde_json::{Value, json};
use stops::{Rec, World};

/// Each tool of the server with a name, a good input for it, and the same order through the terminal.
fn named_and_typed() -> Vec<(&'static str, Value, &'static str)> {
    vec![
        ("brief", json!({}), "kioku brief"),
        ("search", json!({"words": "gate"}), "kioku search gate"),
        ("show", json!({"what": "1"}), "kioku show 1"),
        ("thing", json!({"name": "gate"}), "kioku thing gate --all"),
        (
            "save",
            json!({"kind": "lesson", "title": "t", "body": "b"}),
            "kioku save --kind lesson -- t b",
        ),
        (
            "supersede",
            json!({"number": 1, "reason": "r", "title": "t", "body": "b"}),
            "kioku supersede 1 --reason r -- t b",
        ),
        ("jot", json!({"text": "x"}), "kioku jot x"),
        (
            "open",
            json!({"title": "t", "why": "w"}),
            "kioku open t --why w",
        ),
        ("take", json!({"task": "forge-1"}), "kioku take forge-1"),
        (
            "note",
            json!({"task": "forge-1", "text": "x"}),
            "kioku note forge-1 x",
        ),
        (
            "park",
            json!({"task": "forge-1", "note": "x"}),
            "kioku park forge-1 --note x",
        ),
        (
            "close",
            json!({"task": "forge-1", "outcome": "done", "reason": "r"}),
            "kioku close forge-1 --done --reason r",
        ),
        (
            "session",
            json!({"do": "agree", "key": "k", "text": "x"}),
            "kioku session agree k x",
        ),
        ("session_close", json!({}), "kioku session close"),
    ]
}

/// A turn in which the person asks, the agent writes two files in `forge`, and then makes one call.
fn turn(world: &World, last: impl FnOnce(&mut Rec, &World)) -> Rec {
    let mut rec = world.two_in_forge();
    last(&mut rec, world);
    rec
}

// H1: a call to a tool of the server named after an order counts as that order, whatever the name of the server: the
// close of the turn says the same after it as after the order through the terminal. A tool whose name is not one of
// them is not an order, even when the terminal has an order of that name.
#[test]
fn a_call_to_a_named_tool_is_the_order_of_its_name() -> TestResult {
    let world = World::new()?;
    for server in ["kioku", "plugin_kioku_kioku"] {
        for (tool, input, typed) in named_and_typed() {
            let name = format!("mcp__{server}__{tool}");
            let by_tool = turn(&world, |rec, w| {
                rec.tool(&name, &input, &w.forge, None);
            });
            let by_terminal = turn(&world, |rec, _| {
                rec.bash(typed);
            });
            assert_eq!(
                world.bounces(&by_tool)?,
                world.bounces(&by_terminal)?,
                "{name}"
            );
        }
    }
    let moved = turn(&world, |rec, _| {
        rec.bash("kioku edit forge-1 --title t --reason r");
    });
    assert!(!world.bounces(&moved)?);
    let not_named = turn(&world, |rec, w| {
        rec.tool(
            "mcp__kioku__edit",
            &json!({"task": "forge-1"}),
            &w.forge,
            None,
        );
    });
    assert!(world.bounces(&not_named)?);
    Ok(())
}
