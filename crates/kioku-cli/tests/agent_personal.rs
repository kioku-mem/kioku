//! Giving and revoking personal-drawer permission on an existing agent with `kioku admin agent allow|revoke <name> --personal`.

#[path = "support/harness.rs"]
mod harness;
#[cfg(unix)]
#[path = "support/hookup.rs"]
mod hookup;
#[cfg(unix)]
#[path = "support/machine.rs"]
mod machine;
#[cfg(unix)]
#[path = "support/setup.rs"]
mod setup;

use harness::{Sandbox, TestResult};

/// Extracts the exact single-quoted `kioku ...` command from a refusal message.
#[cfg(unix)]
fn extract_allow_command(stderr: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let (_, rest) = stderr
        .split_once("'kioku ")
        .ok_or_else(|| format!("missing quoted kioku command in: {stderr}"))?;
    let (command, _) = rest
        .split_once('\'')
        .ok_or_else(|| format!("unclosed quote in: {stderr}"))?;
    Ok(command.split_whitespace().map(str::to_owned).collect())
}

#[cfg(unix)]
fn run_in_home(
    computer: &setup::Computer,
    home: &str,
    agent: Option<&str>,
    args: &[&str],
) -> Result<harness::Out, Box<dyn std::error::Error>> {
    let call = computer.call(args).var("KIOKU_HOME", home);
    let call = match agent {
        Some(name) => call.var("KIOKU_AGENT", name),
        None => call,
    };
    call.run()
}

#[cfg(unix)]
fn save_personal_in_home(
    computer: &setup::Computer,
    home: &str,
    agent: &str,
    body: &str,
) -> Result<harness::Out, Box<dyn std::error::Error>> {
    run_in_home(
        computer,
        home,
        Some(agent),
        &[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "knowledge",
            "Allergy",
            body,
        ],
    )
}

// Full installer flow: `kioku setup` registers `assistant` without personal permission; `assistant` is refused on both
// save and read with the exact `allow` command; running that copied command grants permission; `assistant` saves and
// reads in personal; `revoke` denies `assistant` again while the owner still reads what `assistant` saved.
#[cfg(unix)]
#[test]
fn setup_assistant_refusal_allow_use_and_revoke_flow() -> TestResult {
    let computer = setup::Computer::new(&["claude"])?;
    let home = machine::text(&computer.user());
    let expected_hint = "ask the owner to run 'kioku admin agent allow assistant --personal'";
    let search_args = ["search", "--drawer", "personal", "peanut"];

    assert_eq!(computer.run(&["setup"])?.code, 0);

    let denied_save = save_personal_in_home(&computer, &home, "assistant", "Peanut allergy note")?;
    assert_eq!(denied_save.code, 1, "{denied_save:?}");
    assert!(
        denied_save.stderr.contains(expected_hint) && denied_save.stderr.contains("--drawer"),
        "{denied_save:?}"
    );

    let denied_read = run_in_home(&computer, &home, Some("assistant"), &search_args)?;
    assert_eq!(denied_read.code, 1, "{denied_read:?}");
    assert!(
        denied_read.stderr.contains(expected_hint),
        "{denied_read:?}"
    );

    let allow_args = extract_allow_command(&denied_read.stderr)?;
    let allow_refs: Vec<&str> = allow_args.iter().map(String::as_str).collect();
    assert_eq!(run_in_home(&computer, &home, None, &allow_refs)?.code, 0);

    let listed = run_in_home(&computer, &home, None, &["admin", "agent", "list"])?;
    assert!(
        listed.stdout.contains("assistant | agent | personal"),
        "{listed:?}"
    );

    let saved = save_personal_in_home(
        &computer,
        &home,
        "assistant",
        "Peanut allergy note from assistant",
    )?;
    assert_eq!(saved.code, 0, "{saved:?}");

    let found = run_in_home(&computer, &home, Some("assistant"), &search_args)?;
    assert_eq!(found.code, 0, "{found:?}");
    assert!(
        found.stdout.contains("Peanut allergy note from assistant"),
        "{found:?}"
    );

    let revoke_args = ["admin", "agent", "revoke", "assistant", "--personal"];
    assert_eq!(run_in_home(&computer, &home, None, &revoke_args)?.code, 0);
    let listed_after = run_in_home(&computer, &home, None, &["admin", "agent", "list"])?;
    assert!(
        !listed_after.stdout.contains("assistant | agent | personal"),
        "{listed_after:?}"
    );

    let denied_again = run_in_home(&computer, &home, Some("assistant"), &search_args)?;
    assert_eq!(denied_again.code, 1, "{denied_again:?}");
    assert!(
        denied_again.stderr.contains(expected_hint),
        "{denied_again:?}"
    );

    let owner_reads = run_in_home(&computer, &home, Some(setup::USER), &search_args)?;
    assert_eq!(owner_reads.code, 0, "{owner_reads:?}");
    assert!(
        owner_reads
            .stdout
            .contains("Peanut allergy note from assistant"),
        "{owner_reads:?}"
    );
    Ok(())
}

#[test]
fn worker_is_refused_and_never_offered_allow_command() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "wil:worker"])?;

    let add_worker = sandbox
        .kioku(&[
            "admin",
            "agent",
            "add",
            "wal",
            "--kind",
            "worker",
            "--personal",
        ])
        .run()?;
    let allow_worker = sandbox
        .kioku(&["admin", "agent", "allow", "wil", "--personal"])
        .run()?;
    assert_eq!(allow_worker.code, 1, "{allow_worker:?}");
    assert_eq!(allow_worker.stderr, add_worker.stderr);

    let seeded = sandbox
        .kioku(&[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "knowledge",
            "Secret",
            "Owner secret body",
        ])
        .agent("pat")
        .past_the_door()?;
    assert_eq!(seeded.code, 0, "{seeded:?}");

    for args in [
        &["search", "--drawer", "personal", "secret"][..],
        &["show", "1"][..],
        &["jot", "--drawer", "personal", "Worker personal jot"][..],
    ] {
        let out = sandbox.kioku(args).agent("wil").run()?;
        assert_eq!(out.code, 1, "{args:?}: {out:?}");
        assert!(
            !out.stderr.contains("admin agent allow"),
            "worker refusal for {args:?} must not offer allow command: {out:?}"
        );
    }
    Ok(())
}

#[test]
fn missing_owner_idempotent_gate_and_usage_cases() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;

    for verb in ["allow", "revoke"] {
        let missing = sandbox
            .kioku(&["admin", "agent", verb, "ghost", "--personal"])
            .run()?;
        assert_eq!(missing.code, 1, "{verb}: {missing:?}");
        assert!(
            missing.stderr.contains("ghost") && missing.stderr.contains("kioku admin agent list"),
            "{verb}: {missing:?}"
        );
    }

    let revoke_owner = sandbox
        .kioku(&["admin", "agent", "revoke", "pat", "--personal"])
        .run()?;
    assert_eq!(revoke_owner.code, 1, "{revoke_owner:?}");
    assert!(
        revoke_owner
            .stderr
            .contains("the owner is always allowed in the personal drawer"),
        "{revoke_owner:?}"
    );
    let allow_owner = sandbox
        .kioku(&["admin", "agent", "allow", "pat", "--personal"])
        .run()?;
    assert_eq!(allow_owner.code, 0, "{allow_owner:?}");
    assert!(allow_owner.stdout.contains("already"), "{allow_owner:?}");

    for (args, already) in [
        (&["admin", "agent", "allow", "ana", "--personal"][..], false),
        (&["admin", "agent", "allow", "ana", "--personal"][..], true),
        (
            &["admin", "agent", "revoke", "ana", "--personal"][..],
            false,
        ),
        (&["admin", "agent", "revoke", "ana", "--personal"][..], true),
    ] {
        let out = sandbox.kioku(args).agent("pat").run()?;
        assert_eq!(out.code, 0, "{args:?}: {out:?}");
        assert_eq!(out.stdout.contains("already"), already, "{out:?}");
    }
    Ok(())
}

#[test]
fn non_owner_is_refused_and_usage_lists_allow_and_revoke() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;

    for caller in ["ana", "wil"] {
        for verb in ["allow", "revoke"] {
            let gated = sandbox
                .kioku(&["admin", "agent", verb, "bo", "--personal"])
                .agent(caller)
                .run()?;
            assert_eq!(gated.code, 1, "{caller} {verb}: {gated:?}");
            assert!(
                gated.stderr.contains("only the owner"),
                "{caller} {verb}: {gated:?}"
            );
        }
    }

    let admin_usage = sandbox.kioku(&["admin"]).run()?;
    assert_eq!(admin_usage.code, 2, "{admin_usage:?}");
    assert!(
        admin_usage.stderr.contains("allow") && admin_usage.stderr.contains("revoke"),
        "{admin_usage:?}"
    );
    let agent_usage = sandbox.kioku(&["admin", "agent"]).run()?;
    assert_eq!(agent_usage.code, 2, "{agent_usage:?}");
    assert!(
        agent_usage.stderr.contains("admin agent allow")
            && agent_usage.stderr.contains("admin agent revoke"),
        "{agent_usage:?}"
    );
    for bad in [
        &["admin", "agent", "allow", "ana"][..],
        &["admin", "agent", "revoke", "ana"][..],
        &["admin", "agent", "allow", "--personal"][..],
    ] {
        let out = sandbox.kioku(bad).run()?;
        assert_eq!(out.code, 2, "{bad:?}: {out:?}");
    }
    Ok(())
}
