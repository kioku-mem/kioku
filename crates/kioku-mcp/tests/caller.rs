//! Who calls: the agent of the environment of the server, with what the terminal gives it and no more. Without an
//! agent nothing runs, and the command `hook` is refused.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::Value;
use speak::{Launch, TestResult, own_refusal};
use twin::{dump, run_both};

fn status(
    sandbox: &Sandbox,
    agent: &str,
    args: &[&str],
) -> Result<i64, Box<dyn std::error::Error>> {
    let both = run_both(sandbox, Some(agent), None, args, None, None)?;
    both.server.status().ok_or_else(|| "no status".into())
}

// the caller is the agent of the server and the folder decides the drawer: the tool has no way to say another one.
#[test]
fn the_caller_is_the_agent_of_the_environment_of_the_server() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    run_both(
        &sandbox,
        Some("bo"),
        None,
        &["open", "--why", "Who calls", "Whoami"],
        None,
        None,
    )?;
    let who: String = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT created_by FROM task WHERE title = 'Whoami'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(who, "bo");
    let app = sandbox.house().join("projects").join("app");
    run_both(
        &sandbox,
        Some("tia"),
        Some(&app),
        &["open", "--why", "Tied", "Tiedtask"],
        None,
        None,
    )?;
    let tied: String = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT created_by || ' ' || drawer FROM task WHERE title = 'Tiedtask'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(tied, "tia app");
    Ok(())
}

// what the terminal denies to each caller the server denies: admin commands, the personal drawer, a worker that saves,
// the one tied to another drawer and an agent the house does not know.
#[test]
fn what_the_terminal_denies_to_a_caller_the_server_denies() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut codes = std::collections::BTreeMap::new();
    for agent in ["ana", "bo", "wil", "tia", "ghost", "pat"] {
        for (name, args) in [
            ("list", vec!["list"]),
            ("other", vec!["list", "--drawer", "other"]),
            ("admin", vec!["admin", "agent", "list"]),
            (
                "personal",
                vec![
                    "save",
                    "--drawer",
                    "personal",
                    "--kind",
                    "lesson",
                    "Hidden",
                    "private body",
                ],
            ),
            (
                "save-other",
                vec![
                    "save",
                    "--drawer",
                    "other",
                    "--kind",
                    "lesson",
                    "Elsewhere",
                    "other body",
                ],
            ),
            (
                "save",
                vec!["save", "--kind", "lesson", "Loose", "loose body"],
            ),
            ("jot", vec!["jot", "a note"]),
            ("health", vec!["health"]),
        ] {
            codes.insert(format!("{agent}/{name}"), status(&sandbox, agent, &args)?);
        }
    }
    let code = |key: &str| codes.get(key).copied();
    assert_eq!(
        (code("ana/admin"), code("bo/admin"), code("pat/admin")),
        (Some(1), Some(1), Some(0))
    );
    assert_eq!(
        (code("ana/personal"), code("bo/personal")),
        (Some(0), Some(1))
    );
    assert_eq!((code("wil/save"), code("wil/jot")), (Some(1), Some(0)));
    assert_eq!(
        (code("tia/other"), code("tia/save-other"), code("bo/other")),
        (Some(1), Some(1), Some(0))
    );
    assert_eq!(
        (code("ghost/list"), code("ghost/health")),
        (Some(1), Some(1))
    );
    Ok(())
}

/// The commands that write, and one that reads, which a call without a caller must refuse.
const WRITING: [&[&str]; 10] = [
    &["admin", "agent", "add", "intruder"],
    &[
        "admin",
        "drawer",
        "add",
        "zonex",
        "--path",
        "projects/zonex",
    ],
    &["open", "--why", "No caller", "Nocaller"],
    &["jot", "note from nobody"],
    &["list"],
    &["health"],
    &["session", "show"],
    &["admin", "agent", "list"],
    &[],
    &["hook", "claude-code", "session-start"],
];

fn refuses_every_call(launch: &Launch, sandbox: &Sandbox) -> TestResult {
    let before = dump(&sandbox.house())?;
    let mut server = launch.start()?;
    server.handshake()?;
    assert_eq!(
        server.tools(2)?.len(),
        1,
        "the server does not announce its tool without a caller"
    );
    for (index, args) in WRITING.iter().enumerate() {
        let id = i64::try_from(index)?.saturating_add(10);
        let answer = server.call_raw(id, &serde_json::json!({ "args": args }))?;
        let (cause, hint) = own_refusal(&answer, &format!("{args:?}"))?;
        assert!(cause.contains("KIOKU_AGENT"), "{cause}");
        let text = format!("{cause} {hint}").to_lowercase();
        assert!(
            text.contains("launch"),
            "it does not say who sets it: {text}"
        );
    }
    server.finish()?;
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a call without a caller wrote something"
    );
    assert!(!sandbox.house().join("projects").join("zonex").exists());
    Ok(())
}

// the server started without `KIOKU_AGENT`, absent or empty, announces its tool and runs no command: it says who sets the variable.
#[test]
fn without_a_caller_nothing_runs_and_the_refusal_says_who_sets_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    refuses_every_call(&sandbox.launch(), &sandbox)?;
    refuses_every_call(&sandbox.launch().agent(""), &sandbox)?;
    let drawers: i64 = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT count(*) FROM agent WHERE name = 'intruder'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(drawers, 0);
    Ok(())
}

// the server starts without a house and from a folder that belongs to none, and each call says what the terminal says.
#[test]
fn the_server_starts_without_a_house_from_any_folder() -> TestResult {
    let sandbox = Sandbox::new()?;
    let mut server = sandbox
        .launch()
        .agent("bo")
        .no_house()
        .dir(&sandbox.outside())
        .start()?;
    let opening = server.handshake()?;
    assert!(opening.get("instructions").is_some_and(Value::is_string));
    assert_eq!(server.tools(2)?.len(), 1);
    let reply = server.run(3, &["health"], None)?;
    assert_eq!(reply.status(), Some(3), "{reply:?}");
    assert!(
        reply.text().starts_with("kioku unreachable | "),
        "{reply:?}"
    );
    let list = server.run(4, &["list"], None)?;
    assert_eq!(list.status(), Some(3), "{list:?}");
    server.finish()?;
    Ok(())
}

// the command `hook` is refused by the server, with or without a double dash in front, with its own text and nothing run.
#[test]
fn the_hook_command_is_refused_with_or_without_a_double_dash() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let forms: [(&[&str], Option<&str>); 4] = [
        (&["hook", "claude-code", "session-start"], None),
        (&["--", "hook", "claude-code", "session-start"], None),
        (&["hook"], None),
        (
            &["hook", "claude-code", "session-start"],
            Some("{\"cwd\":\"/tmp\",\"session_id\":\"s1\"}"),
        ),
    ];
    for (index, (args, input)) in forms.iter().enumerate() {
        let id = i64::try_from(index)?.saturating_add(10);
        let mut arguments = serde_json::json!({ "args": args });
        if let (Some(text), Some(map)) = (input, arguments.as_object_mut()) {
            map.insert("input".to_owned(), Value::String((*text).to_owned()));
        }
        let answer = server.call_raw(id, &arguments)?;
        let (cause, hint) = own_refusal(&answer, &format!("{args:?}"))?;
        assert!(cause.contains("hook"), "{cause}");
        assert!(
            hint.contains("list"),
            "the hint does not say what can be done: {hint}"
        );
        assert_ne!(cause, "kioku: unknown command 'hook'");
    }
    assert_eq!(
        dump(&sandbox.house())?,
        before,
        "a refused hook wrote something"
    );
    server.finish()?;
    Ok(())
}

// the word `hook` anywhere else is a word like any other, and a second double dash is the terminal's to refuse.
#[test]
fn the_word_hook_elsewhere_is_a_word_like_any_other() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let calls: [&[&str]; 5] = [
        &["jot", "hook"],
        &["search", "--", "hook"],
        &[
            "save",
            "--kind",
            "lesson",
            "hook",
            "a memory about the word hook",
        ],
        &["--", "jot", "after a double dash"],
        &["health"],
    ];
    for (index, args) in calls.iter().enumerate() {
        let reply = server.run(i64::try_from(index)?.saturating_add(10), args, None)?;
        assert_eq!(reply.status(), Some(0), "{args:?}: {reply:?}");
    }
    let twice = server.run(30, &["--", "--", "hook"], None)?;
    assert_eq!(twice.status(), Some(2), "{twice:?}");
    assert!(twice.text().starts_with("kioku: "), "{twice:?}");
    let next = server.run(31, &["health"], None)?;
    assert_eq!(
        next.status(),
        Some(0),
        "the server stopped answering after a refused hook"
    );
    server.finish()?;
    let titles: i64 = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT count(*) FROM memory WHERE title = 'hook'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(titles, 1);
    Ok(())
}
