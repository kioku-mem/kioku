//! Reading the personal drawer requires the same permission as writing it: only the owner and agents registered with
//! `--personal` may read personal memories, tasks, jots or things. Agents without that permission and workers receive
//! a refusal naming the cause and what to do; the owner and allowed agents read as before.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

struct Fixture {
    sandbox: Sandbox,
    personal_task: String,
    personal_mem: String,
    common_mem: String,
}

fn setup_house() -> Result<Fixture, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo", "wil:worker"])?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");

    // Open a personal task and save a personal memory inside it, plus a wired personal thing.
    let opened = sandbox
        .kioku(&[
            "open",
            "--drawer",
            "personal",
            "--why",
            "private health notes",
            "Private medical check",
        ])
        .agent("pat")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let personal_task = opened
        .stdout
        .split_whitespace()
        .nth(1)
        .ok_or("missing task id")?
        .to_owned();

    let saved = sandbox
        .kioku(&[
            "save",
            "--task",
            &personal_task,
            "--kind",
            "decision",
            "--thing",
            "Doctor Vance:person",
            "--",
            "Private blood test",
            "secret-personal-token-xyz Doctor Vance prescribed rest",
        ])
        .agent("pat")
        .past_the_door()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let personal_mem = saved
        .stdout
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .ok_or("missing memory id")?
        .to_owned();

    // Also save a common memory so we can test cross-dispute and non-personal search.
    let common = sandbox
        .kioku(&[
            "save",
            "--drawer",
            "home",
            "--kind",
            "knowledge",
            "--",
            "Common note",
            "ordinary shared knowledge",
        ])
        .agent("bo")
        .past_the_door()?;
    assert_eq!(common.code, 0, "{common:?}");
    let common_mem = common
        .stdout
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .ok_or("missing common memory id")?
        .to_owned();

    let described = sandbox
        .kioku(&[
            "describe",
            "--drawer",
            "personal",
            "Private medical check notes",
        ])
        .agent("pat")
        .run()?;
    assert_eq!(described.code, 0, "{described:?}");

    Ok(Fixture {
        sandbox,
        personal_task,
        personal_mem,
        common_mem,
    })
}

#[test]
fn agent_without_personal_permission_is_refused_every_personal_read_path() -> TestResult {
    let f = setup_house()?;
    let attempts: Vec<Vec<&str>> = vec![
        vec!["show", &f.personal_mem],
        vec!["show", &f.personal_task],
        vec![
            "search",
            "--drawer",
            "personal",
            "secret-personal-token-xyz",
        ],
        vec![
            "search",
            "--task",
            &f.personal_task,
            "secret-personal-token-xyz",
        ],
        vec!["thing", "Doctor Vance", "--drawer", "personal"],
        vec!["brief", "--drawer", "personal"],
        vec!["list", "--saved", "--drawer", "personal"],
        vec!["list", "--drawer", "personal"],
        vec!["history", &f.personal_mem],
        vec!["history", &f.personal_task],
        vec!["ladder", &f.personal_task],
        vec!["duplicates", "--drawer", "personal"],
        vec!["review", "--drawer", "personal"],
        vec!["idle", "--drawer", "personal", "--no-mark"],
        vec!["describe", "--drawer", "personal"],
    ];

    for reader in ["bo", "wil"] {
        for args in &attempts {
            let out = f.sandbox.kioku(args).agent(reader).run()?;
            assert_eq!(
                out.code, 1,
                "{reader} should be refused for {args:?}: {out:?}"
            );
            let combined = out.all();
            for secret in [
                "Private blood test",
                "secret-personal-token-xyz",
                "Private medical check",
            ] {
                assert!(
                    !combined.contains(secret),
                    "{reader} leaked {secret:?} via {args:?}: {out:?}"
                );
            }
            assert!(
                out.stderr.contains("personal")
                    && (out.stderr.contains("--personal") || out.stderr.contains("owner")),
                "{reader} refusal for {args:?} must name cause and remedy: {out:?}"
            );
        }

        // Plain search without --drawer neither returns personal hits nor leaks a personal count hint.
        let plain = f
            .sandbox
            .kioku(&["search", "secret-personal-token-xyz"])
            .agent(reader)
            .run()?;
        assert_eq!(plain.code, 0, "{reader} {plain:?}");
        assert!(
            !plain.all().contains("in the personal drawer"),
            "{reader} should not see personal count hint: {plain:?}"
        );
        assert!(!plain.all().contains("Private blood test"), "{plain:?}");
    }

    // Disputing a common memory against a personal memory must not leak the personal title.
    let dispute = f
        .sandbox
        .kioku(&["dispute", &f.common_mem, "--against", &f.personal_mem])
        .agent("bo")
        .run()?;
    assert_eq!(dispute.code, 1, "{dispute:?}");
    assert!(dispute.stderr.contains("personal"), "{dispute:?}");
    assert!(!dispute.all().contains("Private blood test"), "{dispute:?}");

    // A non-existent memory number still says there is no such memory.
    let missing = f.sandbox.kioku(&["show", "9999"]).agent("bo").run()?;
    assert_eq!(missing.code, 1, "{missing:?}");
    assert!(
        missing.stderr.contains("there is no memory #9999"),
        "{missing:?}"
    );
    Ok(())
}

#[test]
fn owner_and_allowed_agent_read_personal_drawer_as_before() -> TestResult {
    let f = setup_house()?;
    for reader in ["pat", "kai"] {
        let shown = f
            .sandbox
            .kioku(&["show", &f.personal_mem])
            .agent(reader)
            .run()?;
        assert_eq!(shown.code, 0, "{reader} {shown:?}");
        assert!(
            shown.stdout.contains("secret-personal-token-xyz"),
            "{shown:?}"
        );

        let task = f
            .sandbox
            .kioku(&["show", &f.personal_task])
            .agent(reader)
            .run()?;
        assert_eq!(task.code, 0, "{reader} {task:?}");
        assert!(task.stdout.contains("Private blood test"), "{task:?}");

        let searched = f
            .sandbox
            .kioku(&[
                "search",
                "--drawer",
                "personal",
                "secret-personal-token-xyz",
            ])
            .agent(reader)
            .run()?;
        assert_eq!(searched.code, 0, "{reader} {searched:?}");
        assert!(
            searched.stdout.contains("Private blood test"),
            "{searched:?}"
        );

        let hint = f
            .sandbox
            .kioku(&["search", "secret-personal-token-xyz"])
            .agent(reader)
            .run()?;
        assert_eq!(hint.code, 0, "{reader} {hint:?}");
        assert!(hint.stdout.contains("in the personal drawer"), "{hint:?}");

        let thing = f
            .sandbox
            .kioku(&["thing", "Doctor Vance", "--drawer", "personal"])
            .agent(reader)
            .run()?;
        assert_eq!(thing.code, 0, "{reader} {thing:?}");
        assert!(thing.stdout.contains("Private blood test"), "{thing:?}");

        let brief = f
            .sandbox
            .kioku(&["brief", "--drawer", "personal"])
            .agent(reader)
            .run()?;
        assert_eq!(brief.code, 0, "{reader} {brief:?}");
        assert!(
            brief
                .stdout
                .contains("personal drawer | not opened in the brief"),
            "{brief:?}"
        );

        let desc = f
            .sandbox
            .kioku(&["describe", "--drawer", "personal"])
            .agent(reader)
            .run()?;
        assert_eq!(desc.code, 0, "{reader} {desc:?}");
        assert!(
            desc.stdout.contains("Private medical check notes"),
            "{desc:?}"
        );
    }
    Ok(())
}

// a proof does not tell whether the personal drawer has a memory with that number.
#[test]
fn a_personal_memory_is_no_proof_for_who_may_not_read_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    let task = sandbox
        .kioku(&[
            "open",
            "--drawer",
            "home",
            "--why",
            "It is due",
            "Paint the gate",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(task.code, 0, "{task:?}");
    let id: String = sandbox
        .raw()?
        .query_row("SELECT id FROM task", [], |row| row.get(0))?;
    assert_eq!(sandbox.kioku(&["take", &id]).agent("bo").run()?.code, 0);
    let saved = sandbox
        .kioku(&["save", "--drawer", "personal", "--kind", "lesson", "T", "B"])
        .agent("pat")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let close = |number: &str| {
        sandbox
            .kioku(&[
                "close", &id, "--done", "--reason", "Done", "--proof", number,
            ])
            .agent("bo")
            .run()
    };
    let (there, missing) = (close("1")?, close("2")?);
    assert_eq!((there.code, missing.code), (1, 1), "{there:?}");
    assert_eq!(there.stderr.replace("#1", "#2"), missing.stderr);
    Ok(())
}
