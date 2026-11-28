//! `kioku brief` next to the general rules of the line: an agent tied to some drawers is answered for a drawer it does
//! not see as for one that does not exist, and no refusal of the brief is left at a bare no.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{brief_in, lines, section, trace};
use harness::TestResult;
use tasks::{open, opened_id, ready, said};

/// Adds the agent `tia`, tied to the drawer `app`.
fn tie(sandbox: &harness::Sandbox) -> TestResult {
    let added = said(
        sandbox,
        "pat",
        0,
        &["admin", "agent", "add", "tia", "--drawer", "app"],
    )?;
    assert_eq!(added.code, 0, "{added:?}");
    Ok(())
}

// a drawer that an agent tied elsewhere does not see is answered word for word as a drawer that does not exist, with the
// drawers that the agent does see; an agent that is not tied is told the drawers it sees too.
#[test]
fn a_tied_agent_is_answered_for_a_hidden_drawer_as_for_one_that_does_not_exist() -> TestResult {
    let (sandbox, _) = ready()?;
    tie(&sandbox)?;
    let before = trace(&sandbox)?;
    let message = |agent: &str, token: &str| -> Result<String, Box<dyn std::error::Error>> {
        let out = said(&sandbox, agent, 1, &["brief", "--drawer", token])?;
        Ok(out.stderr.replace(token, "<drawer>"))
    };
    let missing = message("tia", "nowhere")?;
    assert!(missing.contains("the drawers you see: app"), "{missing:?}");
    assert!(!missing.contains("home"), "{missing:?}");
    assert_eq!(message("tia", "home")?, missing);
    assert_eq!(message("tia", "personal")?, missing);
    let open_one = message("ana", "nowhere")?;
    assert!(
        open_one.contains("the drawers you see: home, app"),
        "{open_one:?}"
    );
    assert_eq!(trace(&sandbox)?, before);
    Ok(())
}

// the brief of the whole house names no drawer that the tied agent does not see, shows none of its work and counts
// none of it in the rows that it leaves out.
#[test]
fn the_brief_of_the_house_names_no_drawer_that_a_tied_agent_does_not_see() -> TestResult {
    let (sandbox, _) = ready()?;
    tie(&sandbox)?;
    for title in ["Buy a ladder", "Order cement bags", "Hire a plumber"] {
        open(&sandbox, "ana", title)?;
    }
    let made = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--why",
            "Because it is needed",
            "--",
            "Wire the shed",
        ],
    )?;
    let wire = opened_id(&made);
    said(
        &sandbox,
        "kai",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "Because it is needed",
            "--",
            "Pay the secret tax",
        ],
    )?;
    let out = brief_in(&sandbox, "tia", &sandbox.house(), &["--all"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        section(&out, "open:"),
        [format!("  [app] {wire} | Wire the shed")],
        "{out:?}"
    );
    for hidden in ["home", "personal", "ladder", "cement", "plumber", "secret"] {
        assert!(!out.stdout.contains(hidden), "{hidden}: {out:?}");
    }
    assert!(!out.stdout.contains(" more "), "{out:?}");
    assert!(lines(&out).len() <= 27, "{out:?}");
    Ok(())
}

// every refusal of the brief says what to do instead, and none writes anything.
#[test]
fn every_refusal_of_the_brief_says_what_to_do() -> TestResult {
    let (sandbox, _) = ready()?;
    let before = trace(&sandbox)?;
    for (agent, args, code, words) in [
        (
            "ana",
            vec!["brief", "--drawer", "nowhere"],
            1,
            vec![
                "unknown drawer 'nowhere'",
                "ask the owner to add it",
                "the drawers you see",
            ],
        ),
        (
            "ana",
            vec!["brief", "--drawer", "app", "--all"],
            2,
            vec!["use --drawer to open one drawer or --all to open every drawer, not both"],
        ),
        (
            "ana",
            vec!["brief", "extra"],
            2,
            vec!["usage: kioku brief [--drawer <drawer> | --all]"],
        ),
        (
            "ana",
            vec!["brief", "--limit", "3"],
            2,
            vec![
                "does not apply to `kioku brief`",
                "--drawer <drawer> or --all",
            ],
        ),
        (
            "ghost",
            vec!["brief"],
            1,
            vec!["'ghost' is not registered", "ask the owner to add it"],
        ),
    ] {
        let out = said(&sandbox, agent, code, &args)?;
        for word in words {
            assert!(out.stderr.contains(word), "{args:?}: {word}: {out:?}");
        }
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
    }
    let nobody = sandbox.kioku(&["brief"]).run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    for word in [
        "KIOKU_AGENT is not set",
        "the launcher must say who is calling",
    ] {
        assert!(nobody.stderr.contains(word), "{nobody:?}");
    }
    assert_eq!(trace(&sandbox)?, before);
    Ok(())
}
