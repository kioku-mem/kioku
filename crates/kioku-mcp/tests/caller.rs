//! Who calls: the agent of the environment of the server, with what the terminal gives it and no more. Without an
//! agent nothing runs, and the command `hook` is refused.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::{Value, json};
use speak::{Launch, TestResult, own_refusal};
use twin::{Call, dump, run_twin};

/// The status the server gave for the call, after checking that the terminal said and left the same for the words.
fn status(
    sandbox: &Sandbox,
    agent: &str,
    args: &[&str],
    call: &Call,
) -> Result<i64, Box<dyn std::error::Error>> {
    let both = run_twin(sandbox, (Some(agent), None, None), (args, None), call)?;
    both.server.status().ok_or_else(|| "no status".into())
}

fn open(title: &str, why: &str) -> Call {
    Call::tool("memory_open_task", json!({"title": title, "why": why}))
}

fn save(title: &str, body: &str, drawer: Option<&str>) -> Call {
    let mut fields = json!({"kind": "lesson", "title": title, "body": body});
    if let (Some(drawer), Some(map)) = (drawer, fields.as_object_mut()) {
        map.insert("drawer".to_owned(), json!(drawer));
    }
    Call::tool("memory_save", fields)
}

// the caller is the agent of the server and the folder decides the drawer: the tool has no way to say another one.
#[test]
fn the_caller_is_the_agent_of_the_environment_of_the_server() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let words = ["open", "--why", "Who calls", "Whoami"];
    let call = open("Whoami", "Who calls");
    run_twin(&sandbox, (Some("bo"), None, None), (&words, None), &call)?;
    let who: String = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT created_by FROM task WHERE title = 'Whoami'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(who, "bo");
    let app = sandbox.house().join("projects").join("app");
    let words = ["open", "--why", "Tied", "Tiedtask"];
    let call = open("Tiedtask", "Tied");
    run_twin(
        &sandbox,
        (Some("tia"), Some(&app), None),
        (&words, None),
        &call,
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
    let words = |list: &[&str]| -> (Vec<String>, Call) {
        let owned = list.iter().map(|word| (*word).to_owned()).collect();
        (owned, Call::words(list, None))
    };
    let named = |list: &[&str], call: Call| -> (Vec<String>, Call) {
        (list.iter().map(|word| (*word).to_owned()).collect(), call)
    };
    for agent in ["ana", "bo", "wil", "tia", "ghost", "pat"] {
        for (name, (args, call)) in [
            ("list", words(&["list"])),
            ("other", words(&["list", "--drawer", "other"])),
            ("admin", words(&["admin", "agent", "list"])),
            (
                "personal",
                named(
                    &[
                        "save",
                        "--drawer",
                        "personal",
                        "--kind",
                        "lesson",
                        "Hidden",
                        "private body",
                    ],
                    save("Hidden", "private body", Some("personal")),
                ),
            ),
            (
                "save-other",
                named(
                    &[
                        "save",
                        "--drawer",
                        "other",
                        "--kind",
                        "lesson",
                        "Elsewhere",
                        "other body",
                    ],
                    save("Elsewhere", "other body", Some("other")),
                ),
            ),
            (
                "save",
                named(
                    &["save", "--kind", "lesson", "Loose", "loose body"],
                    save("Loose", "loose body", None),
                ),
            ),
            (
                "jot",
                named(
                    &["jot", "a note"],
                    Call::tool("memory_jot", json!({"text": "a note"})),
                ),
            ),
            ("health", words(&["health"])),
        ] {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            codes.insert(
                format!("{agent}/{name}"),
                status(&sandbox, agent, &args, &call)?,
            );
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
        15,
        "the server does not announce its tools without a caller"
    );
    for (index, args) in WRITING.iter().enumerate() {
        let id = i64::try_from(index)?.saturating_add(10);
        let answer = server.call_raw(id, &serde_json::json!({ "words": args }))?;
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
    assert_eq!(server.tools(2)?.len(), 15);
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
        let mut arguments = serde_json::json!({ "words": args });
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

// the server starts no program to reach another machine, and says where that is done; the rest of `sync` runs.
#[test]
fn crossing_with_another_machine_is_refused() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = dump(&sandbox.house())?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let words = ["sync", "peer", "node-b", "--transport", "no-such-program"];
    let answer = server.call_raw(10, &serde_json::json!({ "words": words }))?;
    let (cause, hint) = own_refusal(&answer, "sync peer")?;
    assert!(cause.contains("another machine"), "{cause}");
    assert!(hint.contains("status"), "{hint}");
    assert_eq!(dump(&sandbox.house())?, before);
    let usage = server.run(11, &["sync"], None)?;
    assert_eq!(usage.status(), Some(2), "{usage:?}");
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
    let calls = [
        ("memory_jot", json!({"text": "hook"})),
        ("memory_search", json!({"words": "hook"})),
        (
            "memory_save",
            json!({"kind": "lesson", "title": "hook", "body": "a memory about the word hook"}),
        ),
        ("memory_command", json!({"words": ["--", "list"]})),
        ("memory_command", json!({"words": ["health"]})),
    ];
    for (index, (tool, arguments)) in calls.iter().enumerate() {
        let id = i64::try_from(index)?.saturating_add(10);
        let reply = server.call(id, tool, arguments)?;
        assert_eq!(reply.status(), Some(0), "{arguments}: {reply:?}");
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

/// The commands that only the person runs, in a terminal, with a word of the reason of each refusal.
const OF_THE_PERSON: [(&[&str], &str); 16] = [
    (&["admin", "init", "--owner", "bo"], "only the owner"),
    (&["--owner", "bo", "admin", "init"], "only the owner"),
    (&["--", "admin", "init"], "only the owner"),
    (
        &["admin", "install", "--package", "/tmp/x"],
        "only the owner",
    ),
    (&["admin", "uninstall", "--yes"], "only the owner"),
    (&["admin", "sync", "--yes"], "only the owner"),
    (&["admin", "detect"], "only the owner"),
    (&["admin", "agent", "add", "intruder"], "only the owner"),
    (&["admin", "no-such-thing"], "only the owner"),
    (&["setup"], "only the owner"),
    (&["setup", "--list"], "only the owner"),
    (&["setup", "--undo"], "only the owner"),
    (&["import", "/tmp/all.json", "--to-home", "--yes"], "file"),
    (&["import", "--yes", "/tmp/all.json"], "file"),
    (&["sync", "export", "--out", "memory.jsonl"], "file"),
    (&["sync", "import", "--in=memory.jsonl"], "file"),
];

// what opens houses, starts programs or reads and writes the files that a call names is of the person, also when the server
// was launched with the name of the owner; the words that ask for the help of those commands run.
#[test]
fn what_is_of_the_person_is_refused_to_any_caller() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let before = dump(&sandbox.house())?;
    for agent in ["bo", "wil", "pat"] {
        let mut server = sandbox.launch().agent(agent).start()?;
        server.handshake()?;
        for (index, (words, reason)) in OF_THE_PERSON.iter().enumerate() {
            let id = i64::try_from(index)?.saturating_add(10);
            let answer = server.call_raw(id, &json!({ "words": words }))?;
            let (cause, hint) = own_refusal(&answer, &format!("{agent} {words:?}"))?;
            assert!(cause.contains(reason), "{words:?}: {cause}");
            assert!(hint.contains("terminal"), "{words:?}: {hint}");
        }
        let line = server.call_raw(40, &json!({ "words": "kioku admin init --owner bo" }))?;
        own_refusal(&line, "one line")?;
        for (id, words) in [
            (41, &["help", "admin", "init"][..]),
            (42, &["setup", "--help"]),
        ] {
            let help = server.run(id, words, None)?;
            assert_eq!(help.status(), Some(0), "{words:?}: {help:?}");
        }
        server.finish()?;
    }
    assert_eq!(dump(&sandbox.house())?, before);
    let mut owner = sandbox.launch().agent("pat").start()?;
    owner.handshake()?;
    let status = owner.run(10, &["sync", "status"], None)?;
    assert_eq!(status.status(), Some(0), "{status:?}");
    owner.finish()?;
    Ok(())
}

// from a folder with no house over it, a call does not make one where its agent would be the owner.
#[test]
fn no_call_opens_a_house_in_the_folder_of_the_server() -> TestResult {
    let sandbox = Sandbox::new()?;
    let mut server = sandbox
        .launch()
        .agent("bo")
        .no_house()
        .dir(&sandbox.outside())
        .start()?;
    server.handshake()?;
    let answer = server.call_raw(10, &json!({ "words": ["admin", "init", "--owner", "bo"] }))?;
    own_refusal(&answer, "admin init")?;
    assert!(!sandbox.outside().join(".kioku").exists());
    server.finish()?;
    Ok(())
}
