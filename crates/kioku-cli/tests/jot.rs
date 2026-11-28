//! `kioku jot`: the one way for a worker to write, open to every agent.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

/// A house with the owner `pat`, the agents `ana` and `bo`, `kai` who may write in the personal drawer, the worker
/// `wil` and the drawer `app`.
fn ready() -> Result<(Sandbox, std::path::PathBuf), Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let app = sandbox.add_drawer("app", "projects/app")?;
    Ok((sandbox, app))
}

fn jots(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(sandbox
        .raw()?
        .query_row("SELECT count(*) FROM jot", [], |row| row.get(0))?)
}

fn events(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(sandbox
        .raw()?
        .query_row("SELECT count(*) FROM event", [], |row| row.get(0))?)
}

// the program writes who (the caller), when and that it is unverified, answers in one line, and leaves its event.
#[test]
fn a_jot_says_who_when_and_that_it_is_unverified() -> TestResult {
    let (sandbox, _) = ready()?;
    let before = events(&sandbox)?;
    let jotted = sandbox
        .kioku(&["jot", "First note about omega"])
        .agent("wil")
        .run()?;
    assert_eq!(jotted.code, 0, "{jotted:?}");
    assert_eq!(
        jotted.stdout, "jotted #1 | drawer home | loose | unverified\n",
        "{jotted:?}"
    );
    let row: String = sandbox.raw()?.query_row(
        "SELECT author || '|' || state || '|' || drawer || '|' || coalesce(job, '-') || '|' || text || '|' || (created_at GLOB '2[0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T*Z') FROM jot WHERE id = 1",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(row, "wil|unverified|home|-|First note about omega|1");
    assert_eq!(events(&sandbox)?, before + 1);
    Ok(())
}

// every agent may jot, the numbers are not the numbers of the memories, and the same text twice is two jots.
#[test]
fn any_agent_may_jot_with_its_own_numbers_and_the_same_text_twice_is_two_jots() -> TestResult {
    let (sandbox, _) = ready()?;
    sandbox.save("ana", "lesson", "A memory", "memory body")?;
    sandbox.save("ana", "lesson", "Another memory", "memory body two")?;
    for (agent, number) in [("ana", 1), ("wil", 2), ("wil", 3), ("pat", 4)] {
        let jotted = sandbox
            .kioku(&["jot", "Twice the same"])
            .agent(agent)
            .run()?;
        assert!(
            jotted
                .stdout
                .starts_with(&format!("jotted #{number} | drawer home")),
            "{agent} {jotted:?}"
        );
    }
    let authors: String = sandbox.raw()?.query_row(
        "SELECT group_concat(author, ',') FROM (SELECT author FROM jot ORDER BY id)",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(authors, "ana,wil,wil,pat");
    Ok(())
}

// a text of `-` is read from the input with its lines as they are, and `--` ends the options.
#[test]
fn the_text_may_come_from_the_input_and_a_double_dash_ends_the_options() -> TestResult {
    let (sandbox, _) = ready()?;
    let piped = sandbox
        .kioku(&["jot", "-"])
        .agent("wil")
        .stdin(b"line one\n  line two\n\nline four")
        .run()?;
    assert_eq!(piped.code, 0, "{piped:?}");
    let flag = sandbox
        .kioku(&["jot", "--", "--drawer is a flag"])
        .agent("wil")
        .run()?;
    assert_eq!(flag.code, 0, "{flag:?}");
    let texts: String = sandbox.raw()?.query_row(
        "SELECT group_concat(text, '#') FROM (SELECT text FROM jot ORDER BY id)",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(
        texts,
        "line one\n  line two\n\nline four#--drawer is a flag"
    );
    Ok(())
}

// the drawer is the one of the folder or the one asked for, never a guess; an unknown drawer is named as such.
#[test]
fn the_drawer_is_the_folder_or_the_option_and_never_a_guess() -> TestResult {
    let (sandbox, app) = ready()?;
    let inside = sandbox
        .kioku(&["jot", "In the app drawer"])
        .agent("wil")
        .dir(&app)
        .run()?;
    assert!(
        inside.stdout.starts_with("jotted #1 | drawer app |"),
        "{inside:?}"
    );
    let asked = sandbox
        .kioku(&["jot", "--drawer", "app", "From outside"])
        .agent("wil")
        .dir(&sandbox.outside())
        .run()?;
    assert!(
        asked.stdout.starts_with("jotted #2 | drawer app |"),
        "{asked:?}"
    );
    let before = jots(&sandbox)?;
    let guessed = sandbox
        .kioku(&["jot", "Nowhere to go"])
        .agent("wil")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(guessed.code, 1, "{guessed:?}");
    assert!(guessed.stderr.contains("--drawer"), "{guessed:?}");
    let unknown = sandbox
        .kioku(&["jot", "--drawer", "nowhere", "Nowhere"])
        .agent("wil")
        .run()?;
    assert_eq!(unknown.code, 1, "{unknown:?}");
    assert!(unknown.stderr.contains("unknown drawer"), "{unknown:?}");
    assert_eq!(jots(&sandbox)?, before);
    Ok(())
}

// an empty text, one of spaces or line breaks, or one with a NUL, is badly written and saves nothing.
#[test]
fn an_empty_jot_is_badly_written_and_a_long_one_is_refused() -> TestResult {
    let (sandbox, _) = ready()?;
    for text in ["", "   ", "\t \n"] {
        let out = sandbox.kioku(&["jot", "--", text]).agent("wil").run()?;
        assert_eq!(out.code, 2, "{text:?} {out:?}");
        assert!(out.stderr.contains("empty"), "{text:?} {out:?}");
    }
    let lines = sandbox
        .kioku(&["jot", "-"])
        .agent("wil")
        .stdin(b"\n")
        .run()?;
    assert_eq!(lines.code, 2, "{lines:?}");
    assert!(lines.stderr.contains("empty"), "{lines:?}");
    let nul = sandbox
        .kioku(&["jot", "-"])
        .agent("wil")
        .stdin(b"a\0b")
        .run()?;
    assert_eq!(nul.code, 2, "{nul:?}");
    let long = "x".repeat(100_001);
    let too_long = sandbox
        .kioku(&["jot", "-"])
        .agent("wil")
        .stdin(long.as_bytes())
        .run()?;
    assert_eq!(too_long.code, 2, "{too_long:?}");
    assert_eq!(jots(&sandbox)?, 0);
    let fits = "x".repeat(100_000);
    let ok = sandbox
        .kioku(&["jot", "-"])
        .agent("wil")
        .stdin(fits.as_bytes())
        .run()?;
    assert_eq!(ok.code, 0, "{ok:?}");
    Ok(())
}

// the personal drawer takes jots only from who may write in it, and a tied agent jots only in its drawers.
#[test]
fn a_jot_in_the_personal_drawer_needs_the_permission_and_a_tied_agent_jots_in_its_drawers()
-> TestResult {
    let (sandbox, app) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    for agent in ["wil", "bo"] {
        let refused = sandbox
            .kioku(&["jot", "--drawer", "personal", "Private"])
            .agent(agent)
            .run()?;
        assert_eq!(refused.code, 1, "{agent} {refused:?}");
        assert!(refused.stderr.contains("personal"), "{agent} {refused:?}");
    }
    for agent in ["pat", "kai"] {
        let ok = sandbox
            .kioku(&["jot", "--drawer", "personal", "Private"])
            .agent(agent)
            .run()?;
        assert!(ok.stdout.starts_with("jotted #"), "{agent} {ok:?}");
        assert!(ok.stdout.contains("drawer personal"), "{agent} {ok:?}");
    }
    let outside = sandbox
        .kioku(&["jot", "--drawer", "home", "Outside"])
        .agent("tia")
        .run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    let inside = sandbox
        .kioku(&["jot", "Inside"])
        .agent("tia")
        .dir(&app)
        .run()?;
    assert!(inside.stdout.contains("drawer app"), "{inside:?}");
    assert_eq!(jots(&sandbox)?, 3);
    Ok(())
}

// a jot is written by a caller the house knows, and no more than one text is taken.
#[test]
fn a_jot_needs_a_known_caller_and_one_text() -> TestResult {
    let (sandbox, _) = ready()?;
    let none = sandbox.kioku(&["jot", "x"]).run()?;
    assert_eq!(none.code, 2, "{none:?}");
    assert!(none.stderr.contains("KIOKU_AGENT"), "{none:?}");
    let stranger = sandbox.kioku(&["jot", "x"]).agent("zed").run()?;
    assert_eq!(stranger.code, 1, "{stranger:?}");
    let two = sandbox.kioku(&["jot", "one", "two"]).agent("wil").run()?;
    assert_eq!(two.code, 2, "{two:?}");
    let missing = sandbox.kioku(&["jot"]).agent("wil").run()?;
    assert_eq!(missing.code, 2, "{missing:?}");
    assert_eq!(jots(&sandbox)?, 0);
    Ok(())
}
