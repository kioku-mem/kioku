//! What enters `kioku hook claude-code stop`: one JSON object of up to 8 MiB and 100 levels, of which only the record,
//! the two flags, the folder and the session are used. A broken input is an input with no fields, and with no record
//! there is nothing to look at: `{}`.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use serde_json::{Value, json};
use stops::{World, notice, said_nothing};

/// The text of an input that is good, with `extra` before the closing brace (a comma and fields, or nothing).
fn input_text(world: &World, extra: &str) -> String {
    let record =
        serde_json::to_string(&world.record_path().display().to_string()).unwrap_or_default();
    let cwd = serde_json::to_string(&world.forge.display().to_string()).unwrap_or_default();
    format!("{{\"transcript_path\":{record},\"cwd\":{cwd}{extra}}}")
}

fn with_record(world: &World) -> TestResult {
    std::fs::write(world.record_path(), world.two_in_forge().text())?;
    Ok(())
}

fn deep(levels: usize) -> String {
    format!(",\"x\":{}1{}", "[".repeat(levels), "]".repeat(levels))
}

// an input that is empty, is not JSON, is not an object, is cut, has something after it, is two objects, is not UTF-8,
// is deeper than 100 levels or is bigger than 8 MiB has no fields: `{}`, status 0.
#[test]
fn a_broken_input_is_an_input_with_no_fields() -> TestResult {
    let world = World::new()?;
    with_record(&world)?;
    let good = input_text(&world, "");
    let mut bad: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("text", b"this is not json".to_vec()),
        ("list", b"[]".to_vec()),
        ("string", b"\"cwd\"".to_vec()),
        ("null", b"null".to_vec()),
        ("number", b"123".to_vec()),
        ("true", b"true".to_vec()),
        ("empty object", b"{}".to_vec()),
        (
            "cut",
            good.bytes().take(good.len().saturating_sub(1)).collect(),
        ),
        ("tail", format!("{good} and something behind").into_bytes()),
        ("two objects", format!("{good}{good}").into_bytes()),
        (
            "not UTF-8",
            [b"\xff\xfe".as_slice(), good.as_bytes()].concat(),
        ),
        (
            "20000 levels",
            input_text(&world, &deep(20_000)).into_bytes(),
        ),
        ("101 levels", input_text(&world, &deep(100)).into_bytes()),
    ];
    let pad = "x".repeat(9 * 1_048_576);
    bad.push((
        "9 MiB",
        input_text(&world, &format!(",\"pad\":\"{pad}\"")).into_bytes(),
    ));
    for (name, bytes) in bad {
        said_nothing(world.close_input(Some("bo"), &bytes)?, name)?;
    }
    Ok(())
}

// what is good stays good: 100 levels, no line break at the end, blanks around, 4 MiB of last message, fields that the
// platform may add, a folder that is not a text or not absolute taken as not given.
#[test]
fn a_good_input_is_read_in_all_its_good_forms() -> TestResult {
    let world = World::new()?;
    with_record(&world)?;
    let pad = |size: usize| format!(",\"last_assistant_message\":\"{}\"", "x".repeat(size));
    let good: Vec<(&str, String)> = vec![
        ("99 levels", input_text(&world, &deep(98))),
        ("100 levels", input_text(&world, &deep(99))),
        ("no line break", input_text(&world, "")),
        (
            "blanks around",
            format!("  \n {} \n\n", input_text(&world, "")),
        ),
        ("4 MiB", input_text(&world, &pad(4 * 1_048_576))),
        ("2 MiB", input_text(&world, &pad(2 * 1_048_576))),
        (
            "new fields",
            input_text(
                &world,
                ",\"new\":{\"a\":[1,2,3]},\"background_tasks\":[],\"session_crons\":[]",
            ),
        ),
        (
            "folder not a text",
            input_text(&world, "").replace(
                &format!(
                    "\"cwd\":{}",
                    serde_json::to_string(&world.forge.display().to_string())?
                ),
                "\"cwd\":5",
            ),
        ),
        (
            "folder not absolute",
            input_text(&world, "").replace(
                &format!(
                    "\"cwd\":{}",
                    serde_json::to_string(&world.forge.display().to_string())?
                ),
                "\"cwd\":\"../quarry\"",
            ),
        ),
    ];
    for (name, text) in good {
        let found = world.close_input(Some("bo"), text.as_bytes())?;
        assert!(found.is_some(), "{name} had to bounce");
    }
    Ok(())
}

// `stop_hook_active` is only the boolean true; `agent_id` is only a text that is not empty.
#[test]
fn the_two_flags_are_read_by_their_exact_forms() -> TestResult {
    let world = World::new()?;
    let rec = world.two_in_forge();
    let set = |name: &'static str, value: Value| move |input: &mut Value| input[name] = value;
    said_nothing(
        world.close_with(Some("bo"), &rec, set("stop_hook_active", json!(true)))?,
        "stop_hook_active true",
    )?;
    for value in [
        json!(false),
        json!("true"),
        json!(1),
        json!(null),
        json!([true]),
    ] {
        notice(world.close_with(Some("bo"), &rec, set("stop_hook_active", value.clone()))?)?;
    }
    let both = |input: &mut Value| {
        input["agent_id"] = json!("a1");
        input["agent_type"] = json!("reviewer");
    };
    said_nothing(world.close_with(Some("bo"), &rec, both)?, "a subagent")?;
    for value in [
        json!(""),
        json!(5),
        json!(null),
        json!(["a"]),
        json!({"id": "a"}),
        json!(true),
    ] {
        notice(world.close_with(Some("bo"), &rec, set("agent_id", value))?)?;
    }
    Ok(())
}

// the record is the path of an absolute text; `~/` is the home of the user of the environment; no path, a path that is
// not a text or a relative one is no record; a record that is not a file gives nothing.
#[test]
fn the_record_is_found_by_its_absolute_path_or_by_a_tilde() -> TestResult {
    let world = World::new()?;
    let rec = world.two_in_forge();
    let home = world.sb.user_home();
    std::fs::create_dir_all(home.join(".claude"))?;
    std::fs::write(home.join(".claude/r.jsonl"), rec.text())?;
    std::fs::write(world.house().join("rel.jsonl"), rec.text())?;
    let path = |value: Value| move |input: &mut Value| input["transcript_path"] = value;
    notice(world.close_with(Some("bo"), &rec, path(json!("~/.claude/r.jsonl")))?)?;
    for value in [
        json!(null),
        json!(5),
        json!("rel.jsonl"),
        json!("./rel.jsonl"),
        json!(""),
        json!("~"),
        json!("~x/a"),
        json!(true),
    ] {
        said_nothing(
            world.close_with(Some("bo"), &rec, path(value.clone()))?,
            &value.to_string(),
        )?;
    }
    said_nothing(
        world.close_with(Some("bo"), &rec, |input| {
            if let Some(map) = input.as_object_mut() {
                map.remove("transcript_path");
            }
        })?,
        "no path",
    )?;
    let gone = world.sb.root().join("gone.jsonl");
    said_nothing(
        world.close_with(Some("bo"), &rec, path(json!(gone.display().to_string())))?,
        "no file",
    )?;
    let folder = world.sb.outside();
    said_nothing(
        world.close_with(Some("bo"), &rec, path(json!(folder.display().to_string())))?,
        "a folder",
    )?;
    Ok(())
}
