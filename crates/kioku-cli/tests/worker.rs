//! A worker reads what an agent reads and writes nothing but jots: every other way of writing is refused with the
//! way to leave a jot and to say it in the report, and the database refuses it too.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, numbers};

/// A house with the owner `pat`, the agent `ana`, the worker `wil`, and three memories: one in `home` by `ana`, one
/// personal by `pat` and one more in `home`.
fn ready() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "wil:worker"])?;
    sandbox.save("ana", "lesson", "Note", "upsilon body")?;
    let private = sandbox
        .kioku(&[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "Private",
            "upsilon private body",
        ])
        .agent("pat")
        .run()?;
    assert_eq!(private.code, 0, "{private:?}");
    sandbox.save("ana", "lesson", "Another", "another body")?;
    Ok(sandbox)
}

// a worker reads common drawers like an agent, and is refused in the personal drawer.
#[test]
fn a_worker_reads_what_an_agent_reads() -> TestResult {
    let sandbox = ready()?;
    for (args, wanted) in [
        (vec!["show", "1"], "upsilon body"),
        (vec!["history", "1"], "no replacements"),
    ] {
        let out = sandbox.kioku(&args).agent("wil").run()?;
        assert_eq!(out.code, 0, "{args:?} {out:?}");
        assert!(out.stdout.contains(wanted), "{args:?} {out:?}");
    }
    for args in [
        vec!["show", "2"],
        vec!["search", "--drawer", "personal", "upsilon"],
    ] {
        let out = sandbox.kioku(&args).agent("wil").run()?;
        assert_eq!(out.code, 1, "{args:?} {out:?}");
        assert!(
            out.stderr.contains("personal")
                && !out.all().contains("upsilon private body")
                && !out.all().contains("Private"),
            "{args:?} {out:?}"
        );
    }
    let found = sandbox.kioku(&["search", "upsilon"]).agent("wil").run()?;
    assert_eq!(numbers(&found), [1], "{found:?}");
    Ok(())
}

// every way of writing a memory is refused, the refusal names `kioku jot` and the report, and nothing is saved.
#[test]
fn a_worker_cannot_save_replace_adopt_or_link_and_is_told_to_jot() -> TestResult {
    let sandbox = ready()?;
    let attempts: [&[&str]; 4] = [
        &["save", "--kind", "lesson", "By a worker", "worker body"],
        &[
            "supersede",
            "1",
            "--reason",
            "No",
            "--",
            "By a worker",
            "worker body",
        ],
        &["adopt", "1"],
        &["link", "1", "3"],
    ];
    for attempt in attempts {
        let refused = sandbox.kioku(attempt).agent("wil").run()?;
        assert_eq!(refused.code, 1, "{attempt:?} {refused:?}");
        assert!(
            refused.stderr.contains("kioku jot"),
            "{attempt:?} {refused:?}"
        );
        assert!(refused.stderr.contains("report"), "{attempt:?} {refused:?}");
    }
    let raw = sandbox.raw()?;
    let rows: i64 = raw.query_row(
        "SELECT (SELECT count(*) FROM memory WHERE owner = 'wil') + (SELECT count(*) FROM supersession) + (SELECT count(*) FROM link)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(rows, 0);
    Ok(())
}

// a worker does not run the commands of the owner.
#[test]
fn a_worker_does_not_run_the_commands_of_the_owner() -> TestResult {
    let sandbox = ready()?;
    let refused = sandbox
        .kioku(&["admin", "agent", "add", "zed"])
        .agent("wil")
        .run()?;
    assert_eq!(refused.code, 1, "{refused:?}");
    let listed = sandbox.kioku(&["admin", "agent", "list"]).run()?;
    assert!(!listed.stdout.contains("zed"), "{listed:?}");
    Ok(())
}
