//! The notes of a session: up to eight lines, each with its own key, that say how to work and what is left to check.
//! The same key replaces its line and says what was there, a key takes a line out, what does not fit is refused with
//! its way forward, and the notes are not memory.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use sessions::{first_line, folder, go, names, said_in};
use tasks::{count, ready};

fn say(sandbox: &Sandbox, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    go(sandbox, Some("ana"), Some("s1"), args)
}

fn show(sandbox: &Sandbox) -> Result<Out, Box<dyn std::error::Error>> {
    said_in(sandbox, "ana", "s1", 0, &["session", "show"])
}

fn nothing_in_a_command_with_a_hash(out: &Out) {
    for line in out.all().lines() {
        let hash_and_number = line.match_indices('#').any(|(at, _)| {
            line.get(at.saturating_add(1)..)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit() || c == '<'))
        });
        assert!(!(line.contains("kioku ") && hash_and_number), "{line}");
    }
}

// a session with nothing noted says it is empty and how to fill it, and reading writes nothing.
#[test]
fn an_empty_session_says_how_to_fill_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = show(&sandbox)?;
    assert_eq!(first_line(&out), "session s1 | 0 of 8 | rung none");
    assert_eq!(
        out.stdout.lines().nth(1).map(|l| l.starts_with("empty")),
        Some(true)
    );
    assert!(out.stdout.contains("kioku session agree"), "{out:?}");
    assert!(out.stdout.contains("kioku session pending"), "{out:?}");
    nothing_in_a_command_with_a_hash(&out);
    assert!(!folder(&sandbox).exists());
    let bare = go(&sandbox, Some("ana"), Some("s1"), &["session"])?;
    assert_eq!(bare.stdout, out.stdout);
    Ok(())
}

// an agreement and a pending line keep their kind, and a pending line says who brought it or that it is yours.
#[test]
fn each_line_shows_its_kind_and_who_brought_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = say(
        &sandbox,
        &["session", "agree", "brief", "explain it in one line"],
    )?;
    assert_eq!(
        first.stdout.lines().next(),
        Some("noted brief | agreement | 1 of 8 | session s1")
    );
    nothing_in_a_command_with_a_hash(&first);
    let second = say(
        &sandbox,
        &[
            "session",
            "pending",
            "check-y",
            "look at Y first",
            "--from",
            "Bo",
        ],
    )?;
    assert_eq!(
        second.stdout.lines().next(),
        Some("noted check-y | pending | 2 of 8 | session s1")
    );
    say(
        &sandbox,
        &["session", "pending", "tests", "the slow test is not run"],
    )?;
    let shown = show(&sandbox)?;
    assert_eq!(first_line(&shown), "session s1 | 3 of 8 | rung none");
    let wanted = [
        "- brief (agreement): explain it in one line",
        "- check-y (pending, from bo): look at Y first",
        "- tests (pending, yours): the slow test is not run",
    ];
    let lines: Vec<&str> = shown.stdout.lines().skip(1).collect();
    assert_eq!(lines, wanted);
    assert!(!shown.stdout.contains("empty"));
    Ok(())
}

// the same key replaces its line, says what was there, does not repeat the new text and answers in few lines; a key
// goes from pending to agreement and stays one line; keys do not care for capitals.
#[test]
fn the_same_key_replaces_its_line_and_says_what_was_there() -> TestResult {
    let (sandbox, _) = ready()?;
    say(
        &sandbox,
        &["session", "agree", "brief", "explain it in one line"],
    )?;
    say(
        &sandbox,
        &["session", "pending", "tests", "the test is not run"],
    )?;
    let changed = say(
        &sandbox,
        &["session", "agree", "Brief", "explain it in three lines"],
    )?;
    assert_eq!(
        changed.stdout.lines().next(),
        Some("changed brief | agreement | 2 of 8 | session s1")
    );
    assert!(
        changed
            .stdout
            .contains("was: brief (agreement): explain it in one line"),
        "{changed:?}"
    );
    assert!(!changed.stdout.contains("three lines"), "{changed:?}");
    assert!(changed.stdout.lines().count() <= 4, "{changed:?}");
    let promoted = say(
        &sandbox,
        &["session", "agree", "tests", "the test runs now"],
    )?;
    assert_eq!(
        promoted.stdout.lines().next(),
        Some("changed tests | agreement | 2 of 8 | session s1")
    );
    assert!(
        promoted
            .stdout
            .contains("was: tests (pending, yours): the test is not run"),
        "{promoted:?}"
    );
    let shown = show(&sandbox)?;
    assert_eq!(shown.stdout.matches("- brief ").count(), 1);
    assert_eq!(shown.stdout.matches("- tests ").count(), 1);
    assert!(
        shown
            .stdout
            .contains("- tests (agreement): the test runs now"),
        "{shown:?}"
    );
    assert!(!shown.stdout.contains("one line"), "{shown:?}");
    Ok(())
}

// a key takes its line out and says what it was; a key that is not there is refused with the ones that are, and
// writes nothing.
#[test]
fn a_line_is_dropped_by_its_key() -> TestResult {
    let (sandbox, _) = ready()?;
    say(
        &sandbox,
        &["session", "agree", "brief", "explain it in one line"],
    )?;
    say(
        &sandbox,
        &[
            "session",
            "pending",
            "check-y",
            "look at Y first",
            "--from",
            "bo",
        ],
    )?;
    let dropped = say(&sandbox, &["session", "drop", "check-y"])?;
    assert_eq!(
        dropped.stdout.lines().next(),
        Some("dropped check-y | 1 of 8 | session s1")
    );
    assert!(
        dropped
            .stdout
            .contains("was: check-y (pending, from bo): look at Y first"),
        "{dropped:?}"
    );
    let shown = show(&sandbox)?;
    assert!(shown.stdout.contains("- brief "), "{shown:?}");
    assert!(!shown.stdout.contains("check-y"), "{shown:?}");
    let before = std::fs::read(folder(&sandbox).join("s1.json"))?;
    let missing = say(&sandbox, &["session", "drop", "nothing"])?;
    assert_eq!(missing.code, 1, "{missing:?}");
    assert!(
        missing.stderr.contains("nothing") && missing.stderr.contains("brief"),
        "{missing:?}"
    );
    nothing_in_a_command_with_a_hash(&missing);
    assert_eq!(std::fs::read(folder(&sandbox).join("s1.json"))?, before);
    Ok(())
}

// eight lines fill the notes: a new key is refused with the number and the way to make room, a key that is there
// still changes, and dropping a line makes room.
#[test]
fn eight_lines_fill_the_notes() -> TestResult {
    let (sandbox, _) = ready()?;
    for n in 1..=8 {
        let key = format!("line{n}");
        let out = say(&sandbox, &["session", "agree", &key, "a line"])?;
        assert_eq!(
            out.stdout.lines().next(),
            Some(format!("noted {key} | agreement | {n} of 8 | session s1").as_str())
        );
    }
    let before = std::fs::read(folder(&sandbox).join("s1.json"))?;
    for kind in ["agree", "pending"] {
        let full = say(&sandbox, &["session", kind, "ninth", "does not fit"])?;
        assert_eq!(full.code, 1, "{full:?}");
        assert!(
            full.stderr.contains('8') && full.stderr.contains("kioku session drop"),
            "{full:?}"
        );
        nothing_in_a_command_with_a_hash(&full);
    }
    assert_eq!(std::fs::read(folder(&sandbox).join("s1.json"))?, before);
    let changed = say(
        &sandbox,
        &["session", "agree", "line1", "changed while full"],
    )?;
    assert_eq!(
        changed.stdout.lines().next(),
        Some("changed line1 | agreement | 8 of 8 | session s1")
    );
    say(&sandbox, &["session", "drop", "line2"])?;
    let room = say(&sandbox, &["session", "pending", "ninth", "fits now"])?;
    assert_eq!(
        room.stdout.lines().next(),
        Some("noted ninth | pending | 8 of 8 | session s1")
    );
    Ok(())
}

// what does not fit is a badly written command: exit 2, the cause, no trace and nothing saved. Letters are
// counted, not bytes. A word for who brought a line speaks of who and not of the key.
#[test]
fn what_does_not_fit_is_refused_and_nothing_is_saved() -> TestResult {
    let (sandbox, _) = ready()?;
    say(&sandbox, &["session", "agree", "brief", "one line"])?;
    let before = std::fs::read(folder(&sandbox).join("s1.json"))?;
    let long = "x".repeat(201);
    let bad_key = "k".repeat(25);
    let cases: [(&[&str], &str); 8] = [
        (&["session", "agree", "brief", &long], "200"),
        (&["session", "agree", "brief", "two\nlines"], "one line"),
        (&["session", "agree", "brief", "   "], "empty"),
        (&["session", "agree", "brief", ""], "empty"),
        (&["session", "agree", "with space", "x"], "key"),
        (&["session", "agree", &bad_key, "x"], "key"),
        (&["session", "agree", "#one", "x"], "key"),
        (
            &["session", "pending", "who-key", "x", "--from", "two names"],
            "who",
        ),
    ];
    for (args, word) in cases {
        let out = say(&sandbox, args)?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert!(out.stderr.contains(word), "{args:?}: {out:?}");
        assert_eq!(std::fs::read(folder(&sandbox).join("s1.json"))?, before);
    }
    let who = say(
        &sandbox,
        &["session", "pending", "who-key", "x", "--from", "two names"],
    )?;
    assert!(!who.stderr.contains("key"), "{who:?}");
    let letters = "\u{f1}".repeat(200);
    assert_eq!(
        say(&sandbox, &["session", "agree", "wide", &letters])?.code,
        0
    );
    let too_many = "\u{f1}".repeat(201);
    assert_eq!(
        say(&sandbox, &["session", "agree", "wide", &too_many])?.code,
        2
    );
    let key_24 = "k".repeat(24);
    assert_eq!(
        say(
            &sandbox,
            &["session", "agree", &key_24, "a key of 24 letters"]
        )?
        .code,
        0
    );
    Ok(())
}

// a control character in a text is kept and comes out escaped, never raw.
#[test]
fn a_control_character_comes_out_escaped() -> TestResult {
    let (sandbox, _) = ready()?;
    let said = say(
        &sandbox,
        &["session", "agree", "red", "red \u{1b}[31m text"],
    )?;
    assert_eq!(said.code, 0, "{said:?}");
    let shown = show(&sandbox)?;
    assert!(!shown.stdout.contains('\u{1b}'), "{shown:?}");
    assert!(shown.stdout.contains("\\u{1b}[31m"), "{shown:?}");
    let changed = say(&sandbox, &["session", "agree", "red", "plain"])?;
    assert!(!changed.stdout.contains('\u{1b}'), "{changed:?}");
    Ok(())
}

// eight commands at once, three times over, lose no line.
#[test]
fn eight_commands_at_once_lose_no_line() -> TestResult {
    let (sandbox, _) = ready()?;
    for round in 1..=3 {
        let session = format!("par{round}");
        std::thread::scope(|scope| {
            let sandbox = &sandbox;
            let session = &session;
            let runs: Vec<_> = (1..=8)
                .map(|n| {
                    scope.spawn(move || {
                        let key = format!("p{n}");
                        let text = format!("parallel {n}");
                        go(
                            sandbox,
                            Some("ana"),
                            Some(session),
                            &["session", "agree", &key, &text],
                        )
                        .map_or(-1, |out| out.code)
                    })
                })
                .collect();
            for run in runs {
                assert_eq!(run.join().unwrap_or(-1), 0);
            }
        });
        let shown = said_in(&sandbox, "ana", &session, 0, &["session", "show"])?;
        assert_eq!(
            first_line(&shown),
            format!("session {session} | 8 of 8 | rung none")
        );
        for n in 1..=8 {
            assert!(
                shown
                    .stdout
                    .contains(&format!("- p{n} (agreement): parallel {n}\n")),
                "{shown:?}"
            );
        }
    }
    Ok(())
}

// the notes are not memory: they leave no memory, jot, event or task behind, and they do not need the database.
#[test]
fn the_notes_are_not_memory_and_do_not_need_the_database() -> TestResult {
    let (sandbox, _) = ready()?;
    let rows = "SELECT (SELECT count(*) FROM memory) + (SELECT count(*) FROM jot) + (SELECT count(*) FROM event) + (SELECT count(*) FROM task)";
    let before = count(&sandbox, rows)?;
    say(&sandbox, &["session", "agree", "brief", "one line"])?;
    say(&sandbox, &["session", "pending", "tests", "to run"])?;
    say(&sandbox, &["session", "drop", "tests"])?;
    assert_eq!(count(&sandbox, rows)?, before);
    std::fs::write(sandbox.database(), b"this is not a database")?;
    let health = sandbox.kioku(&["health"]).agent("ana").run()?;
    assert_eq!(health.code, 3, "{health:?}");
    for agent in [Some("ana"), Some("wil"), None] {
        let shown = go(&sandbox, agent, Some("s1"), &["session", "show"])?;
        assert_eq!(shown.code, 0, "{shown:?}");
        assert!(
            shown.stdout.contains("- brief (agreement): one line"),
            "{shown:?}"
        );
    }
    let noted = go(
        &sandbox,
        None,
        Some("s1"),
        &["session", "pending", "alone", "no base and no agent"],
    )?;
    assert_eq!(noted.code, 0, "{noted:?}");
    let dropped = go(
        &sandbox,
        Some("wil"),
        Some("s1"),
        &["session", "drop", "alone"],
    )?;
    assert_eq!(dropped.code, 0, "{dropped:?}");
    assert!(names(&folder(&sandbox)).contains(&"s1.json".to_owned()));
    Ok(())
}
