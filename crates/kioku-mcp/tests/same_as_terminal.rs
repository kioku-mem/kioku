//! The same command by the terminal program and by the server: the same text, the same status, the same database.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::{Value, json};
use speak::TestResult;
use twin::{Both, Call, run_alike, run_both, run_twin};

fn both(sandbox: &Sandbox, agent: &str, args: &[&str]) -> TestResult {
    run_both(sandbox, Some(agent), None, args, None, None)?;
    Ok(())
}

/// The words by the terminal and the call of the tool `tool` by the server, as `agent`.
fn twin(
    sandbox: &Sandbox,
    agent: &str,
    args: &[&str],
    tool: &str,
    fields: Value,
) -> Result<Both, Box<dyn std::error::Error>> {
    run_twin(
        sandbox,
        (Some(agent), None, None),
        (args, None),
        &Call::tool(tool, fields),
    )
}

// writing: a memory, a task with a child, a note, the cycle of a task and a closing, each says the same and leaves the same rows.
#[test]
fn a_write_by_the_server_says_and_leaves_what_the_terminal_does() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let parent = twin(
        &sandbox,
        "bo",
        &["open", "--why", "The gate sags", "Mend the gate"],
        "memory_open_task",
        json!({"title": "Mend the gate", "why": "The gate sags"}),
    )?;
    let id = parent.terminal.task_id();
    twin(
        &sandbox,
        "bo",
        &[
            "open",
            "--parent",
            &id,
            "--why",
            "The hinge squeaks",
            "Oil the hinge",
        ],
        "memory_open_task",
        json!({"title": "Oil the hinge", "why": "The hinge squeaks", "parent": id}),
    )?;
    for (title, body) in [
        ("Loose lesson", "plain body of the loose lesson"),
        ("Second lesson", "another plain body"),
    ] {
        let fields = json!({"kind": "lesson", "title": title, "body": body});
        twin(
            &sandbox,
            "bo",
            &["save", "--kind", "lesson", title, body],
            "memory_save",
            fields,
        )?;
    }
    twin(
        &sandbox,
        "bo",
        &["jot", "a short note"],
        "memory_jot",
        json!({"text": "a short note"}),
    )?;
    let on_task = json!({"text": "a note on a task", "task": id});
    twin(
        &sandbox,
        "bo",
        &["jot", "--task", &id, "a note on a task"],
        "memory_jot",
        on_task,
    )?;
    twin(
        &sandbox,
        "bo",
        &["take", &id],
        "memory_take_task",
        json!({"task": id}),
    )?;
    let note = json!({"task": id, "text": "a signed note"});
    twin(
        &sandbox,
        "bo",
        &["note", &id, "a signed note"],
        "memory_note_task",
        note,
    )?;
    let park = json!({"task": id, "note": "Parked for now"});
    twin(
        &sandbox,
        "bo",
        &["park", &id, "--note", "Parked for now"],
        "memory_park_task",
        park,
    )?;
    twin(
        &sandbox,
        "bo",
        &[
            "supersede",
            "1",
            "--reason",
            "Better text",
            "Loose lesson two",
            "better body",
        ],
        "memory_supersede",
        json!({"number": 1, "reason": "Better text", "title": "Loose lesson two", "body": "better body"}),
    )?;
    both(&sandbox, "bo", &["link", "2", "3"])?;
    Ok(())
}

// reading: lists, a task, a memory, a search, the health line, the brief and the ladder say the same.
#[test]
fn a_read_by_the_server_says_what_the_terminal_does() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let opened = sandbox.ok("bo", &["open", "--why", "The gate sags", "Mend the gate"])?;
    let id = opened.task_id();
    sandbox.ok(
        "bo",
        &[
            "save",
            "--kind",
            "lesson",
            "Hinge lesson",
            "oil the hinge twice",
        ],
    )?;
    sandbox.ok("bo", &["jot", "a note about the hinge"])?;
    for args in [
        &["list"][..],
        &["list", "--all"],
        &["list", "--closed"],
        &["list", "--drawers"],
        &["history", &id],
        &["health"],
        &["ladder"],
    ] {
        both(&sandbox, "bo", args)?;
    }
    twin(
        &sandbox,
        "bo",
        &["show", "1"],
        "memory_show",
        json!({"what": "1"}),
    )?;
    let hinge = json!({"words": "hinge"});
    twin(
        &sandbox,
        "bo",
        &["search", "--", "hinge"],
        "memory_search",
        hinge,
    )?;
    let body = json!({"words": "body"});
    twin(
        &sandbox,
        "bo",
        &["search", "--all", "--", "body"],
        "memory_search",
        body,
    )?;
    twin(&sandbox, "bo", &["brief"], "memory_brief", json!({}))?;
    let home = json!({"drawer": "home"});
    twin(
        &sandbox,
        "bo",
        &["brief", "--drawer", "home"],
        "memory_brief",
        home,
    )?;
    for args in [
        &["admin", "agent", "list"][..],
        &["admin", "drawer", "list"],
    ] {
        both(&sandbox, "pat", args)?;
    }
    Ok(())
}

// the lists with `--parents` say the same by the server and by the terminal: the parent in the line of a child, and the
// line of what did not fit repeats the option.
#[test]
fn the_list_with_parents_by_the_server_says_what_the_terminal_does() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mother = sandbox
        .ok("bo", &["open", "--why", "The gate sags", "Mend the gate"])?
        .task_id();
    sandbox.ok(
        "bo",
        &[
            "open",
            "--parent",
            &mother,
            "--why",
            "The hinge squeaks",
            "Oil the hinge",
        ],
    )?;
    for args in [
        &["list", "--parents"][..],
        &["list", "--all", "--parents"],
        &["list", "--ready", "--parents", "--limit", "1"],
    ] {
        let both = run_both(&sandbox, Some("bo"), None, args, None, None)?;
        assert_eq!(both.server.status(), Some(0), "{args:?}");
        let text = both.server.text();
        if args.contains(&"--limit") {
            assert!(
                text.contains("1 more; show more with --parents --limit <n>"),
                "{text}"
            );
        } else {
            assert!(
                text.contains(&format!(" | child of {mother} | Oil the hinge")),
                "{text}"
            );
        }
    }
    Ok(())
}

// a refusal is status 1, a command badly written is 2, no words at all is 2, a stop that asks is 4: each is marked as an error.
#[test]
fn a_refusal_a_bad_command_and_a_stop_keep_their_own_status() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let refusal = twin(
        &sandbox,
        "bo",
        &["show", "999"],
        "memory_show",
        json!({"what": "999"}),
    )?;
    assert_eq!(refusal.server.status(), Some(1));
    assert!(
        refusal.server.text().starts_with("kioku: "),
        "{:?}",
        refusal.server
    );
    for args in [&["list", "--bogus"][..], &["frobnicate"], &[]] {
        let bad = run_both(&sandbox, Some("bo"), None, args, None, None)?;
        assert_eq!(bad.server.status(), Some(2), "{args:?}");
        assert_eq!(bad.server.is_error, Some(true));
    }
    let parent = sandbox
        .ok("bo", &["open", "--why", "wk", "Workwork"])?
        .task_id();
    let old = sandbox
        .ok(
            "bo",
            &["open", "--parent", &parent, "--why", "wv", "Oldstep"],
        )?
        .task_id();
    let closer = sandbox
        .ok(
            "bo",
            &["open", "--parent", &parent, "--why", "wa", "Closerstep"],
        )?
        .task_id();
    let memory = sandbox
        .ok(
            "bo",
            &[
                "save",
                "--task",
                &closer,
                "--kind",
                "lesson",
                "Keys",
                &format!("ka kb kc answers {old}"),
            ],
        )?
        .memory_number();
    let stop = twin(
        &sandbox,
        "bo",
        &[
            "close",
            &closer,
            "--done",
            "--proof",
            &memory,
            "--reason",
            "Keys tuned",
        ],
        "memory_close_task",
        json!({"task": closer, "outcome": "done", "proof": memory, "reason": "Keys tuned"}),
    )?;
    assert_eq!(stop.server.status(), Some(4), "{:?}", stop.server);
    assert!(
        stop.server.text().starts_with("not closed "),
        "{:?}",
        stop.server
    );
    Ok(())
}

// a house that does not answer says status 3 and the same line as the terminal, whatever the reason.
#[test]
fn a_house_that_does_not_answer_says_status_3_like_the_terminal() -> TestResult {
    let sandbox = Sandbox::new()?;
    let missing = sandbox.root().join("no-such-house");
    let said = run_alike(&sandbox, Some("pat"), Some(&missing), &["health"])?;
    assert_eq!(said.server.status(), Some(3));
    assert!(
        said.server.text().starts_with("kioku unreachable | "),
        "{:?}",
        said.server
    );
    let none = run_alike(&sandbox, Some("bo"), None, &["list"])?;
    assert_eq!(none.server.status(), Some(3), "{:?}", none.server);
    let broken = sandbox.root().join("broken");
    std::fs::create_dir_all(broken.join(".kioku"))?;
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database, just a text long enough to be taken for one",
    )?;
    let torn = run_alike(&sandbox, Some("pat"), Some(&broken), &["health"])?;
    assert_eq!(torn.server.status(), Some(3), "{:?}", torn.server);
    Ok(())
}

// the folder the server runs in decides the drawer, as it does for the terminal.
#[test]
fn the_folder_of_the_server_decides_the_drawer() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let app = sandbox.house().join("projects").join("app");
    let open = |title: &str, why: &str| {
        Call::tool("memory_open_task", json!({"title": title, "why": why}))
    };
    let words = ["open", "--why", "In the app", "App task"];
    let call = open("App task", "In the app");
    let opened = run_twin(
        &sandbox,
        (Some("bo"), Some(&app), None),
        (&words, None),
        &call,
    )?;
    assert!(
        opened.server.text().contains("drawer app"),
        "{:?}",
        opened.server
    );
    let brief = Call::tool("memory_brief", json!({}));
    run_twin(
        &sandbox,
        (Some("bo"), Some(&app), None),
        (&["brief"], None),
        &brief,
    )?;
    let words = ["open", "--why", "Tied", "Tied task"];
    let call = open("Tied task", "Tied");
    let tied = run_twin(
        &sandbox,
        (Some("tia"), Some(&app), None),
        (&words, None),
        &call,
    )?;
    assert!(
        tied.server.text().contains("drawer app"),
        "{:?}",
        tied.server
    );
    Ok(())
}

// with `KIOKU_SESSION` in the server environment the tools of the session use it, as the terminal does.
#[test]
fn the_session_of_the_server_environment_is_the_one_its_tools_use() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let ses1 = |args: &[&str], fields: Value| {
        let call = Call::tool("memory_session", fields);
        run_twin(
            &sandbox,
            (Some("bo"), None, Some("ses1")),
            (args, None),
            &call,
        )
    };
    let agreed = ses1(
        &["session", "agree", "rule", "Work in small steps"],
        json!({"do": "agree", "key": "rule", "text": "Work in small steps"}),
    )?;
    assert_eq!(agreed.server.status(), Some(0), "{:?}", agreed.server);
    let shown = ses1(&["session", "show"], json!({"do": "show"}))?;
    assert!(
        shown.server.text().contains("Work in small steps"),
        "{:?}",
        shown.server
    );
    assert!(
        shown.server.text().starts_with("session ses1 | "),
        "{:?}",
        shown.server
    );
    ses1(
        &["session", "pending", "check", "Read the notes again"],
        json!({"do": "pending", "key": "check", "text": "Read the notes again"}),
    )?;
    run_both(&sandbox, Some("bo"), None, &["ladder"], None, Some("ses1"))?;
    Ok(())
}
