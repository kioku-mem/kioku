//! The long name and the aliases of a drawer, checked by running the executable.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};

fn owner(sandbox: &Sandbox, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox.kioku(args).run()
}

fn agent(sandbox: &Sandbox, name: &str, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox.kioku(args).agent(name).run()
}

/// A house with the drawers `app` and `dos`, the agents `ana`, `wil` (a worker) and `tia` (tied to `app`).
fn house(sandbox: &Sandbox) -> TestResult {
    sandbox.open_house("pat", &["ana", "wil:worker"])?;
    sandbox.add_drawer("app", "projects/app")?;
    sandbox.add_drawer("dos", "projects/dos")?;
    let tied = owner(
        sandbox,
        &["admin", "agent", "add", "tia", "--drawer", "app"],
    )?;
    assert_eq!(tied.code, 0, "{tied:?}");
    Ok(())
}

fn stored(sandbox: &Sandbox) -> Result<String, Box<dyn std::error::Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT (SELECT group_concat(id || '~' || name, ';') FROM (SELECT * FROM drawer ORDER BY id)) || ' ' || coalesce((SELECT group_concat(alias || '~' || drawer, ';') FROM (SELECT * FROM drawer_alias ORDER BY alias)), '')",
        [],
        |row| row.get(0),
    )?)
}

// a drawer gets a long name, with an alias when one is given, and naming it again keeps its aliases.
#[test]
fn a_drawer_is_named_with_an_alias_and_renamed_without_losing_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let named = owner(
        &sandbox,
        &[
            "admin",
            "drawer",
            "name",
            "app",
            "The Application",
            "--alias",
            "ap",
        ],
    )?;
    assert_eq!(named.code, 0, "{named:?}");
    assert_eq!(named.stdout, "named app | The Application | alias ap\n");
    let listed = owner(&sandbox, &["admin", "drawer", "list"])?;
    assert!(
        listed
            .stdout
            .contains("app | projects/app | The Application | aliases ap\n"),
        "{listed:?}"
    );
    let again = owner(
        &sandbox,
        &["admin", "drawer", "name", "ap", "Application two"],
    )?;
    assert_eq!(again.stdout, "named app | Application two\n");
    let listed = owner(&sandbox, &["admin", "drawer", "list"])?;
    assert!(
        listed
            .stdout
            .contains("app | projects/app | Application two | aliases ap\n"),
        "{listed:?}"
    );
    let plain = owner(&sandbox, &["admin", "drawer", "list"])?;
    assert!(
        plain.stdout.contains("dos | projects/dos | dos\n"),
        "{plain:?}"
    );
    Ok(())
}

// the alias works wherever a drawer is asked for, also for the agent tied to that drawer.
#[test]
fn the_alias_works_where_a_drawer_is_asked_for() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let named = owner(
        &sandbox,
        &[
            "admin",
            "drawer",
            "name",
            "app",
            "The Application",
            "--alias",
            "ap",
        ],
    )?;
    assert_eq!(named.code, 0, "{named:?}");
    let opened = agent(
        &sandbox,
        "ana",
        &["open", "--drawer", "ap", "--why", "x", "Through the alias"],
    )?;
    assert!(opened.stdout.contains("drawer app"), "{opened:?}");
    let saved = agent(
        &sandbox,
        "ana",
        &[
            "save",
            "--drawer",
            "ap",
            "--kind",
            "lesson",
            "By alias",
            "alias body",
        ],
    )?;
    assert!(saved.stdout.contains("drawer app"), "{saved:?}");
    let jotted = agent(
        &sandbox,
        "ana",
        &["jot", "--drawer", "ap", "A jot by alias"],
    )?;
    assert!(jotted.stdout.contains("drawer app"), "{jotted:?}");
    let found = agent(&sandbox, "ana", &["search", "--drawer", "ap", "alias"])?;
    assert!(found.stdout.contains("drawer app"), "{found:?}");
    for who in ["ana", "tia", "wil"] {
        let listed = agent(&sandbox, who, &["list", "--drawer", "ap"])?;
        assert!(listed.stdout.starts_with("drawer app:"), "{who} {listed:?}");
    }
    let to = owner(
        &sandbox,
        &["admin", "agent", "add", "kai", "--drawer", "ap"],
    )?;
    assert_eq!(to.code, 0, "{to:?}");
    Ok(())
}

// a blank name or one of more than 200 letters is badly written; letters count, not bytes.
#[test]
fn a_long_name_has_one_to_two_hundred_letters() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let before = stored(&sandbox)?;
    for name in ["", "   ", &"x".repeat(201), &"\u{f1}".repeat(201)] {
        let out = owner(&sandbox, &["admin", "drawer", "name", "app", name])?;
        assert_eq!(out.code, 2, "{out:?}");
        assert!(out.stderr.contains("200"), "{out:?}");
        assert_eq!(stored(&sandbox)?, before);
    }
    for name in ["x".repeat(200), "\u{f1}".repeat(200)] {
        let out = owner(&sandbox, &["admin", "drawer", "name", "app", &name])?;
        assert_eq!(out.code, 0, "{out:?}");
        let kept: String =
            sandbox
                .raw()?
                .query_row("SELECT name FROM drawer WHERE id = 'app'", [], |r| r.get(0))?;
        assert_eq!(kept, name);
    }
    Ok(())
}

// what is badly written or points nowhere changes nothing, and a bad alias leaves the name as it was.
#[test]
fn a_bad_alias_or_drawer_changes_nothing() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let before = stored(&sandbox)?;
    for (args, code) in [
        (vec!["dos", "Two", "--alias", "AP"], 2),
        (vec!["dos", "Two", "--alias", "a b"], 2),
        (vec!["dos", "Two", "--alias", ""], 2),
        (vec!["dos"], 2),
        (vec!["nowhere", "Nothing"], 1),
    ] {
        let mut full = vec!["admin", "drawer", "name"];
        full.extend(&args);
        let out = owner(&sandbox, &full)?;
        assert_eq!(out.code, code, "{full:?} {out:?}");
        assert_eq!(stored(&sandbox)?, before, "{full:?}");
    }
    let missing = owner(&sandbox, &["admin", "drawer", "name", "nowhere", "Nothing"])?;
    assert!(missing.stderr.contains("nowhere"), "{missing:?}");
    Ok(())
}

// the personal drawer takes neither a name nor an alias.
#[test]
fn the_personal_drawer_is_not_named_and_takes_no_alias() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let before = stored(&sandbox)?;
    for args in [
        &["admin", "drawer", "name", "personal", "Mine"][..],
        &[
            "admin", "drawer", "name", "personal", "Mine", "--alias", "pp",
        ][..],
        &["admin", "drawer", "alias", "personal", "pp"][..],
    ] {
        let out = owner(&sandbox, args)?;
        assert_eq!(out.code, 1, "{args:?} {out:?}");
        assert!(out.stderr.contains("personal"), "{args:?} {out:?}");
        assert_eq!(stored(&sandbox)?, before, "{args:?}");
    }
    Ok(())
}

// an alias that is another drawer's alias or id is refused, naming that drawer.
#[test]
fn an_alias_does_not_take_the_place_of_another_drawers_name() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let named = owner(
        &sandbox,
        &[
            "admin",
            "drawer",
            "name",
            "app",
            "The Application",
            "--alias",
            "ap",
        ],
    )?;
    assert_eq!(named.code, 0, "{named:?}");
    let before = stored(&sandbox)?;
    for args in [
        &["admin", "drawer", "alias", "dos", "ap"][..],
        &["admin", "drawer", "alias", "dos", "app"][..],
        &["admin", "drawer", "name", "dos", "Two", "--alias", "ap"][..],
        &["admin", "drawer", "name", "dos", "Two", "--alias", "app"][..],
        &["admin", "drawer", "name", "dos", "Two", "--alias", "home"][..],
    ] {
        let out = owner(&sandbox, args)?;
        assert_eq!(out.code, 1, "{args:?} {out:?}");
        let owner_named = if args.last() == Some(&"home") {
            "home"
        } else {
            "app"
        };
        assert!(out.stderr.contains(owner_named), "{args:?} {out:?}");
        assert_eq!(stored(&sandbox)?, before, "{args:?}");
    }
    Ok(())
}

// only the owner names a drawer or gives it an alias.
#[test]
fn only_the_owner_names_a_drawer() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let before = stored(&sandbox)?;
    for who in ["ana", "wil", "tia"] {
        for args in [
            &["admin", "drawer", "name", "dos", "Mine"][..],
            &["admin", "drawer", "name", "dos", "Mine", "--alias", "zz"][..],
            &["admin", "drawer", "alias", "dos", "zz"][..],
        ] {
            let out = agent(&sandbox, who, args)?;
            assert_eq!(out.code, 1, "{who} {args:?} {out:?}");
            assert!(out.stderr.contains("owner"), "{who} {args:?} {out:?}");
        }
    }
    assert_eq!(stored(&sandbox)?, before);
    Ok(())
}

// what a person wrote as a name comes out as data: a line break does not pretend to be another line.
#[test]
fn a_name_with_a_line_break_does_not_pretend_to_be_two_lines() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let named = owner(
        &sandbox,
        &[
            "admin",
            "drawer",
            "name",
            "dos",
            "Odd\nfake line",
            "--alias",
            "sc",
        ],
    )?;
    assert_eq!(named.code, 0, "{named:?}");
    assert_eq!(named.stdout, "named dos | Odd\\nfake line | alias sc\n");
    let listed = owner(&sandbox, &["admin", "drawer", "list"])?;
    assert!(listed.stdout.contains("Odd\\nfake line"), "{listed:?}");
    assert!(
        !listed.stdout.lines().any(|l| l.starts_with("fake")),
        "{listed:?}"
    );
    Ok(())
}
