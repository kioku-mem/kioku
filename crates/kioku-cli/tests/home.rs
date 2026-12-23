//! Rules about the house and about who calls, checked by running the executable.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

// the house is the folder named by KIOKU_HOME, or the first folder above with a .kioku folder.
#[test]
fn init_makes_the_database_with_three_drawers_and_writes_nothing_outside() -> TestResult {
    let sandbox = Sandbox::new()?;
    let init = sandbox.kioku(&["admin", "init", "--owner", "pat"]).run()?;
    assert_eq!(init.code, 0, "{init:?}");
    assert!(sandbox.database().is_file());
    assert_eq!(std::fs::read_dir(sandbox.user_home())?.count(), 0);
    assert_eq!(std::fs::read_dir(sandbox.outside())?.count(), 0);
    let drawers = sandbox.kioku(&["admin", "drawer", "list"]).run()?;
    assert_eq!(drawers.code, 0, "{drawers:?}");
    assert!(drawers.stdout.contains("home") && drawers.stdout.contains("personal"));
    assert!(!drawers.stdout.contains("system"));
    Ok(())
}

#[test]
fn a_house_is_opened_only_once() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;
    let again = sandbox.kioku(&["admin", "init", "--owner", "pat"]).run()?;
    assert_eq!(again.code, 1, "{again:?}");
    Ok(())
}

#[test]
fn a_relative_house_becomes_absolute() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let saved = sandbox
        .kioku(&["save", "--drawer", "home", "--kind", "lesson", "T", "B"])
        .home_var("../house")
        .dir(&sandbox.outside())
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    Ok(())
}

#[test]
fn without_the_variable_the_first_marked_folder_above_is_the_house() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let deep = sandbox.house().join("a/b");
    std::fs::create_dir_all(&deep)?;
    let listed = sandbox
        .kioku(&["admin", "agent", "list"])
        .no_home()
        .dir(&deep)
        .run()?;
    assert_eq!(listed.code, 0, "{listed:?}");
    assert!(listed.stdout.contains("ana"));
    Ok(())
}

/// Opens a house in the home folder of the user, owned by `uma`.
fn open_in_user_home(sandbox: &Sandbox) -> TestResult {
    let opened = sandbox
        .kioku(&["admin", "init", "--owner", "uma"])
        .home_var(&sandbox.user_home().to_string_lossy())
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    Ok(())
}

// with no variable and no house above, the house is the home folder of the user when it has a .kioku folder, and
// there is none when it has not.
#[test]
fn with_no_house_above_the_home_folder_of_the_user_is_the_house() -> TestResult {
    let sandbox = Sandbox::new()?;
    let list = || {
        sandbox
            .kioku(&["admin", "agent", "list"])
            .no_home()
            .dir(&sandbox.outside())
            .run()
    };
    let none = list()?;
    assert_eq!(none.code, 3, "{none:?}");
    assert_eq!(
        none.stderr,
        "kioku: no house found: set KIOKU_HOME, or work inside a folder that has a .kioku folder\n"
    );
    open_in_user_home(&sandbox)?;
    let listed = list()?;
    assert_eq!(listed.code, 0, "{listed:?}");
    assert!(listed.stdout.contains("uma"), "{listed:?}");
    Ok(())
}

// a house above the folder, and KIOKU_HOME, both win over the home folder of the user.
#[test]
fn a_house_above_and_the_variable_win_over_the_home_folder() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;
    open_in_user_home(&sandbox)?;
    let deep = sandbox.house().join("a/b");
    std::fs::create_dir_all(&deep)?;
    let above = sandbox
        .kioku(&["admin", "agent", "list"])
        .no_home()
        .dir(&deep);
    let named = sandbox
        .kioku(&["admin", "agent", "list"])
        .dir(&sandbox.outside());
    for run in [above, named] {
        let listed = run.run()?;
        assert_eq!(listed.code, 0, "{listed:?}");
        assert!(
            listed.stdout.contains("pat") && !listed.stdout.contains("uma"),
            "{listed:?}"
        );
    }
    Ok(())
}

#[test]
fn no_house_exits_with_3_and_names_the_variable() -> TestResult {
    let sandbox = Sandbox::new()?;
    for args in [
        &["save", "--kind", "lesson", "T", "B"][..],
        &["show", "1"][..],
    ] {
        let out = sandbox
            .kioku(args)
            .no_home()
            .dir(&sandbox.outside())
            .agent("ana")
            .run()?;
        assert_eq!(out.code, 3, "{out:?}");
        assert!(out.stderr.contains("KIOKU_HOME"), "{out:?}");
    }
    let missing = sandbox
        .kioku(&["show", "1"])
        .home_var("no/such/folder")
        .agent("ana")
        .run()?;
    assert_eq!(missing.code, 3, "{missing:?}");
    Ok(())
}

// the caller comes from KIOKU_AGENT; without it the code is 2, and a stranger gets 1.
#[test]
fn no_agent_exits_with_2_and_names_the_variable() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let out = sandbox
        .kioku(&["save", "--kind", "lesson", "T", "B"])
        .run()?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stderr.contains("KIOKU_AGENT"), "{out:?}");
    let empty = sandbox
        .kioku(&["save", "--kind", "lesson", "T", "B"])
        .agent("")
        .run()?;
    assert_eq!(empty.code, 2, "{empty:?}");
    Ok(())
}

#[test]
fn an_agent_that_is_not_registered_exits_with_1_and_is_named() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    for args in [
        &["save", "--kind", "lesson", "T", "B"][..],
        &["show", "1"][..],
    ] {
        let out = sandbox.kioku(args).agent("nobody").run()?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stderr.contains("nobody"), "{out:?}");
    }
    Ok(())
}

// Admin commands run without an agent or as the owner.
#[test]
fn admin_commands_are_for_the_owner_only() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let refused = sandbox
        .kioku(&["admin", "agent", "add", "zed"])
        .agent("ana")
        .run()?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(refused.stderr.contains("owner"), "{refused:?}");
    for args in [
        &["admin", "drawer", "add", "mine", "--path", "mine"][..],
        &["admin", "drawer", "alias", "home", "casa"][..],
        &["admin", "drawer", "list"][..],
        &["admin", "agent", "list"][..],
        &["admin", "doctor"][..],
    ] {
        let out = sandbox.kioku(args).agent("ana").run()?;
        assert_eq!(out.code, 1, "{args:?} {out:?}");
        assert!(out.stderr.contains("owner"), "{out:?}");
    }
    let allowed = sandbox
        .kioku(&["admin", "agent", "add", "zed"])
        .agent("pat")
        .run()?;
    assert_eq!(allowed.code, 0, "{allowed:?}");
    let stranger = sandbox
        .kioku(&["admin", "agent", "list"])
        .agent("nobody")
        .run()?;
    assert_eq!(stranger.code, 1, "{stranger:?}");
    Ok(())
}

#[test]
fn agents_are_listed_with_their_class() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "wk:worker"])?;
    let listed = sandbox.kioku(&["admin", "agent", "list"]).run()?;
    assert_eq!(listed.code, 0, "{listed:?}");
    let lines: Vec<&str> = listed.stdout.lines().collect();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("pat") && l.contains("owner"))
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("ana") && l.contains("agent"))
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("wk") && l.contains("worker"))
    );
    Ok(())
}

#[test]
fn a_bad_agent_name_or_a_repeated_one_is_refused() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let repeated = sandbox.kioku(&["admin", "agent", "add", "ana"]).run()?;
    assert_eq!(repeated.code, 1, "{repeated:?}");
    let bad = sandbox
        .kioku(&["admin", "agent", "add", "Bad Name"])
        .run()?;
    assert_eq!(bad.code, 2, "{bad:?}");
    let kind = sandbox
        .kioku(&["admin", "agent", "add", "x", "--kind", "owner"])
        .run()?;
    assert_eq!(kind.code, 2, "{kind:?}");
    Ok(())
}

// The schema is versioned: a newer database is refused with code 3 and the word version.
#[test]
fn a_database_from_a_newer_program_is_refused() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let raw = rusqlite::Connection::open(sandbox.database())?;
    raw.execute(
        "UPDATE meta SET value = '999' WHERE key = 'schema_version'",
        [],
    )?;
    drop(raw);
    let out = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert_eq!(out.code, 3, "{out:?}");
    assert!(out.stderr.contains("version"), "{out:?}");
    Ok(())
}

#[test]
fn a_file_that_is_not_a_database_is_refused_with_3() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    std::fs::write(sandbox.database(), vec![7_u8; 4096])?;
    let out = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert_eq!(out.code, 3, "{out:?}");
    Ok(())
}

// who calls with the name of an agent opens no house, not even as its owner: it would rule in it.
#[test]
fn an_agent_opens_no_house() -> TestResult {
    let sandbox = Sandbox::new()?;
    let project = sandbox.user_home().join("project");
    std::fs::create_dir_all(&project)?;
    open_in_user_home(&sandbox)?;
    for owner in ["assistant", "uma"] {
        let out = sandbox
            .kioku(&["admin", "init", "--owner", owner])
            .no_home()
            .dir(&project)
            .agent(owner)
            .run()?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stderr.contains("only the owner"), "{out:?}");
        assert!(out.stderr.contains("KIOKU_AGENT"), "{out:?}");
        assert!(!project.join(".kioku").exists());
    }
    Ok(())
}
