//! The session of the notes comes only from `KIOKU_SESSION`; each session keeps its own notes in a private file of the
//! house, outside the database, that any agent or none can use; closing the session archives them and picking the
//! session up again brings them back; with no house the commands say how to give one.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use sessions::{first_line, folder, go, mode, names, said_in};
use tasks::{count, ready};

const COMMANDS: [&[&str]; 5] = [
    &["session", "show"],
    &["session", "agree", "brief", "x"],
    &["session", "pending", "tests", "x"],
    &["session", "drop", "brief"],
    &["session", "close"],
];

// with no session the commands say who gives it and write nothing; no other variable stands in for it.
#[test]
fn without_a_session_the_program_does_not_guess() -> TestResult {
    let (sandbox, _) = ready()?;
    for args in COMMANDS {
        let out = go(&sandbox, Some("ana"), None, args)?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert!(out.stderr.contains("KIOKU_SESSION"), "{out:?}");
        assert!(out.stderr.contains("launches"), "{out:?}");
        let guess = sandbox
            .kioku(args)
            .agent("ana")
            .env("CLAUDE_CODE_SESSION_ID", "guess")
            .env("KIOKU_SESION", "guess")
            .env("KIOKU_SESSION", "")
            .run()?;
        assert_eq!(guess.code, 2, "{args:?}: {guess:?}");
        assert!(guess.stderr.contains("KIOKU_SESSION"), "{guess:?}");
    }
    assert!(!folder(&sandbox).exists());
    Ok(())
}

// a session that is not a name is refused, and nothing is written, not even outside the folder of the sessions.
#[test]
fn a_session_that_is_not_a_name_is_refused() -> TestResult {
    let (sandbox, _) = ready()?;
    let long = "x".repeat(129);
    for bad in ["../outside", "a/b", "with space", "caf\u{e9}", "a.b", &long] {
        for args in COMMANDS {
            let out = go(&sandbox, Some("ana"), Some(bad), args)?;
            assert_eq!(out.code, 2, "{bad:?} {args:?}: {out:?}");
            assert!(out.stderr.contains("KIOKU_SESSION"), "{out:?}");
        }
    }
    assert!(!folder(&sandbox).exists());
    assert!(!sandbox.house().join(".kioku").join("outside.json").exists());
    assert!(!sandbox.house().join("outside.json").exists());
    let widest = "x".repeat(128);
    said_in(
        &sandbox,
        "ana",
        &widest,
        0,
        &["session", "agree", "brief", "x"],
    )?;
    Ok(())
}

// each session has its own notes; changing session shows empty notes and going back finds the first ones again.
#[test]
fn each_session_has_its_own_notes() -> TestResult {
    let (sandbox, _) = ready()?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["session", "agree", "brief", "one line"],
    )?;
    let other = said_in(&sandbox, "ana", "s2", 0, &["session", "show"])?;
    assert_eq!(first_line(&other), "session s2 | 0 of 8 | rung none");
    assert!(other.stdout.contains("empty"), "{other:?}");
    let back = said_in(&sandbox, "ana", "s1", 0, &["session", "show"])?;
    assert_eq!(first_line(&back), "session s1 | 1 of 8 | rung none");
    assert!(back.stdout.contains("one line"), "{back:?}");
    Ok(())
}

// two sessions that differ only in case keep two notes, also on a disk that does not tell case apart.
#[test]
fn sessions_that_differ_only_in_case_have_their_own_notes() -> TestResult {
    let (sandbox, _) = ready()?;
    for (session, text) in [("Ab", "upper line"), ("ab", "lower line")] {
        said_in(
            &sandbox,
            "ana",
            session,
            0,
            &["session", "agree", "brief", text],
        )?;
    }
    for (session, text) in [("Ab", "upper line"), ("ab", "lower line")] {
        let shown = said_in(&sandbox, "ana", session, 0, &["session", "show"])?;
        assert_eq!(
            first_line(&shown),
            format!("session {session} | 1 of 8 | rung none")
        );
        assert!(shown.stdout.contains(text), "{shown:?}");
    }
    Ok(())
}

// any agent, a worker and a caller with no agent write and read their notes, also a pending line of somebody else.
#[test]
fn any_agent_or_none_uses_the_notes() -> TestResult {
    let (sandbox, _) = ready()?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["session", "agree", "brief", "one line"],
    )?;
    for agent in [Some("wil"), Some("bo"), Some("kai"), None] {
        let shown = go(&sandbox, agent, Some("s1"), &["session", "show"])?;
        assert_eq!(shown.code, 0, "{agent:?}: {shown:?}");
        assert!(shown.stdout.contains("one line"), "{shown:?}");
    }
    let by_worker = go(
        &sandbox,
        Some("wil"),
        Some("s1"),
        &[
            "session",
            "pending",
            "w",
            "a worker leaves this",
            "--from",
            "bo",
        ],
    )?;
    assert_eq!(by_worker.code, 0, "{by_worker:?}");
    let by_nobody = go(
        &sandbox,
        None,
        Some("s1"),
        &["session", "pending", "n", "nobody leaves this"],
    )?;
    assert_eq!(by_nobody.code, 0, "{by_nobody:?}");
    let shown = said_in(&sandbox, "ana", "s1", 0, &["session", "show"])?;
    assert_eq!(first_line(&shown), "session s1 | 3 of 8 | rung none");
    assert!(
        shown
            .stdout
            .contains("- w (pending, from bo): a worker leaves this"),
        "{shown:?}"
    );
    Ok(())
}

// the notes are a private file of the house and the database knows nothing of them.
#[test]
fn the_notes_are_a_private_file_outside_the_database() -> TestResult {
    let (sandbox, _) = ready()?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["session", "agree", "brief", "a private sentence"],
    )?;
    if cfg!(unix) {
        assert_eq!(mode(&folder(&sandbox))?, 0o700);
        assert_eq!(mode(&folder(&sandbox).join("s1.json"))?, 0o600);
    }
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 0);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM jot")?, 0);
    for name in names(&sandbox.house().join(".kioku")) {
        if name.starts_with("kioku.db") {
            let bytes = std::fs::read(sandbox.house().join(".kioku").join(&name))?;
            let found = bytes
                .windows(18)
                .any(|window| window == b"a private sentence");
            assert!(!found, "the text is inside {name}");
        }
    }
    Ok(())
}

// closing archives the notes in a private place, closing again says so, and the first reading of a session that is
// picked up again brings the notes back; closing an empty session leaves nothing.
#[test]
fn closing_archives_and_picking_the_session_up_brings_it_back() -> TestResult {
    let (sandbox, _) = ready()?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["session", "agree", "brief", "one line"],
    )?;
    let closed = said_in(&sandbox, "ana", "s1", 0, &["session", "close"])?;
    assert!(
        closed
            .stdout
            .lines()
            .last()
            .is_some_and(|line| line.starts_with("session archived")),
        "{closed:?}"
    );
    let archive = folder(&sandbox).join("archive");
    assert!(!folder(&sandbox).join("s1.json").exists());
    if cfg!(unix) {
        assert_eq!(mode(&archive)?, 0o700);
        assert_eq!(mode(&archive.join("s1.json"))?, 0o600);
    }
    let again = said_in(&sandbox, "ana", "s1", 0, &["session", "close"])?;
    assert!(
        first_line(&again).starts_with("session already archived"),
        "{again:?}"
    );
    assert!(!again.stdout.contains("empty"), "{again:?}");
    let back = said_in(&sandbox, "ana", "s1", 0, &["session", "show"])?;
    assert_eq!(first_line(&back), "session s1 | 1 of 8 | rung none");
    assert!(folder(&sandbox).join("s1.json").exists());
    assert!(!archive.join("s1.json").exists());
    let empty = said_in(&sandbox, "ana", "s7", 0, &["session", "close"])?;
    assert!(first_line(&empty).starts_with("session empty"), "{empty:?}");
    assert!(!folder(&sandbox).join("s7.json").exists());
    assert!(!archive.join("s7.json").exists());
    Ok(())
}

// without a house the commands say how to give one with KIOKU_HOME and create no folder.
#[test]
fn without_a_house_it_says_how_to_give_one() -> TestResult {
    let (sandbox, _) = ready()?;
    let nowhere = sandbox.outside().join("nowhere");
    let missing = sandbox
        .kioku(&["session", "agree", "brief", "x"])
        .home_var(&nowhere.to_string_lossy())
        .agent("ana")
        .session("s1")
        .run()?;
    assert_eq!(missing.code, 3, "{missing:?}");
    assert!(missing.stderr.contains("KIOKU_HOME"), "{missing:?}");
    assert!(!nowhere.exists());
    let none = sandbox
        .kioku(&["session", "show"])
        .no_home()
        .dir(&sandbox.outside())
        .session("s1")
        .run()?;
    assert_eq!(none.code, 3, "{none:?}");
    assert!(none.stderr.contains("KIOKU_HOME"), "{none:?}");
    let plain = sandbox.outside().join("plain");
    std::fs::create_dir_all(&plain)?;
    let unmarked = sandbox
        .kioku(&["session", "agree", "brief", "x"])
        .home_var(&plain.to_string_lossy())
        .session("s1")
        .run()?;
    assert_eq!(unmarked.code, 3, "{unmarked:?}");
    assert!(unmarked.stderr.contains("KIOKU_HOME"), "{unmarked:?}");
    assert!(names(&plain).is_empty());
    Ok(())
}
