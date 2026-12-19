//! `kioku duplicates`, `kioku duplicates --tasks` and `kioku review` only read: after all of them, in every form,
//! every row of every table of the database is as it was.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{language, memory, task, whole_house};
use tasks::{count, ready, run, said};

fn seed(sandbox: &harness::Sandbox) -> TestResult {
    language(sandbox, "english")?;
    let first = memory(
        sandbox,
        "ana",
        "",
        "Harbor gate latch",
        "It sticks in rain.",
    )?;
    memory(sandbox, "bo", "", "Harbor gate latch", "It sticks in rain.")?;
    let pump = memory(
        sandbox,
        "ana",
        "",
        "Pump valve leaks",
        "Check the pump valve.",
    )?;
    said(
        sandbox,
        "ana",
        0,
        &[
            "supersede",
            &first.to_string(),
            "--reason",
            "Newer",
            "--",
            "Latch again",
            "It sticks.",
        ],
    )?;
    said(sandbox, "ana", 0, &["pin", &pump.to_string(), "RULES.md"])?;
    let mine = task(sandbox, "ana", "", "", "Mend the harbor gate")?;
    task(sandbox, "ana", "", "", "Mend the harbor gate quickly")?;
    said(sandbox, "ana", 0, &["take", &mine])?;
    said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--why",
            "x",
            "--",
            "Pay the dock fee",
        ],
    )?;
    said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Bills of the workshop",
            "--name",
            "Shed",
            "--why",
            "x",
        ],
    )?;
    said(
        sandbox,
        "ana",
        0,
        &["open", "--why", "x", "--idea", "Paint the boat"],
    )?;
    Ok(())
}

// a house with everything the dump has to hold: events, memories (alike ones, a replaced one and a pinned one), tasks
// (one taken, one for the owner, an area and an idea), steps and the settings. The dump is not empty in any of them, so
// that "as it was" says something.
#[test]
fn the_whole_database_is_as_it_was_after_the_two_commands_in_every_form() -> TestResult {
    let (sandbox, _) = ready()?;
    seed(&sandbox)?;
    for table in ["event", "memory", "task", "task_step", "meta", "pin"] {
        assert!(
            count(&sandbox, &format!("SELECT count(*) FROM {table}"))? > 0,
            "{table} is empty"
        );
    }
    let before = whole_house(&sandbox)?;
    for args in [
        &["duplicates"][..],
        &["duplicates", "--all"],
        &["duplicates", "--tasks"],
        &["duplicates", "--tasks", "--all"],
        &["review"],
        &["review", "--all"],
    ] {
        for agent in ["ana", "bo"] {
            let out = run(&sandbox, agent, args)?;
            assert_eq!(out.code, 0, "{args:?} as {agent}: {out:?}");
        }
    }
    for (agent, code) in [("kai", 0), ("pat", 0), ("bo", 1)] {
        let out = run(&sandbox, agent, &["review", "--drawer", "personal"])?;
        assert_eq!(out.code, code, "personal as {agent}: {out:?}");
    }
    assert_eq!(whole_house(&sandbox)?, before);
    Ok(())
}
