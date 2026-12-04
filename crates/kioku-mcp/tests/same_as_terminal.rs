//! The same command by the terminal program and by the server: the same text, the same status, the same database.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use speak::TestResult;
use twin::{run_alike, run_both};

fn both(sandbox: &Sandbox, agent: &str, args: &[&str]) -> TestResult {
    run_both(sandbox, Some(agent), None, args, None, None)?;
    Ok(())
}

// writing: a memory, a task with a child, a note, the cycle of a task and a closing, each says the same and leaves the same rows.
#[test]
fn a_write_by_the_server_says_and_leaves_what_the_terminal_does() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let parent = run_both(
        &sandbox,
        Some("bo"),
        None,
        &["open", "--why", "The gate sags", "Mend the gate"],
        None,
        None,
    )?;
    let id = parent.terminal.task_id();
    both(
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
    )?;
    both(
        &sandbox,
        "bo",
        &[
            "save",
            "--kind",
            "lesson",
            "Loose lesson",
            "plain body of the loose lesson",
        ],
    )?;
    both(
        &sandbox,
        "bo",
        &[
            "save",
            "--kind",
            "lesson",
            "Second lesson",
            "another plain body",
        ],
    )?;
    both(&sandbox, "bo", &["jot", "a short note"])?;
    both(&sandbox, "bo", &["jot", "--task", &id, "a note on a task"])?;
    both(&sandbox, "bo", &["take", &id])?;
    both(&sandbox, "bo", &["note", &id, "a signed note"])?;
    both(&sandbox, "bo", &["park", &id, "--note", "Parked for now"])?;
    both(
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
        &["show", "1"],
        &["history", &id],
        &["search", "--", "hinge"],
        &["search", "--all", "--", "body"],
        &["health"],
        &["brief"],
        &["brief", "--all"],
        &["ladder"],
    ] {
        both(&sandbox, "bo", args)?;
    }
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
    let refusal = run_both(&sandbox, Some("bo"), None, &["show", "999"], None, None)?;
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
    let stop = run_both(
        &sandbox,
        Some("bo"),
        None,
        &[
            "close",
            &closer,
            "--done",
            "--proof",
            &memory,
            "--reason",
            "Keys tuned",
        ],
        None,
        None,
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
    let opened = run_both(
        &sandbox,
        Some("bo"),
        Some(&app),
        &["open", "--why", "In the app", "App task"],
        None,
        None,
    )?;
    assert!(
        opened.server.text().contains("drawer app"),
        "{:?}",
        opened.server
    );
    run_both(&sandbox, Some("bo"), Some(&app), &["brief"], None, None)?;
    let tied = run_both(
        &sandbox,
        Some("tia"),
        Some(&app),
        &["open", "--why", "Tied", "Tied task"],
        None,
        None,
    )?;
    assert!(
        tied.server.text().contains("drawer app"),
        "{:?}",
        tied.server
    );
    Ok(())
}

// without `KIOKU_SESSION` the session commands say what the terminal says; with it in the server environment they use it.
#[test]
fn the_session_is_the_one_of_the_server_environment_and_never_one_of_its_own() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let none = run_both(&sandbox, Some("bo"), None, &["session", "show"], None, None)?;
    assert_ne!(none.server.status(), Some(0), "{:?}", none.server);
    run_both(&sandbox, Some("bo"), None, &["ladder"], None, None)?;
    let agreed = run_both(
        &sandbox,
        Some("bo"),
        None,
        &["session", "agree", "rule", "Work in small steps"],
        None,
        Some("ses1"),
    )?;
    assert_eq!(agreed.server.status(), Some(0), "{:?}", agreed.server);
    let shown = run_both(
        &sandbox,
        Some("bo"),
        None,
        &["session", "show"],
        None,
        Some("ses1"),
    )?;
    assert!(
        shown.server.text().contains("Work in small steps"),
        "{:?}",
        shown.server
    );
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &["session", "pending", "check", "Read the notes again"],
        None,
        Some("ses1"),
    )?;
    Ok(())
}
