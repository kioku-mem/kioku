//! An agent tied to some drawers sees and writes in those drawers and in no other.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, numbers};

/// A house with the owner `pat`, the agents `ana` and `bo`, the drawer `app`, `tia` tied to `app` and `pia` tied to
/// `app` and the personal drawer. Memory 1 is in `home`, 2 in `app`, 3 and 4 in the personal drawer.
fn ready() -> Result<(Sandbox, std::path::PathBuf), Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    let app = sandbox.add_drawer("app", "projects/app")?;
    for args in [
        &["admin", "agent", "add", "tia", "--drawer", "app"][..],
        &[
            "admin",
            "agent",
            "add",
            "pia",
            "--drawer",
            "app",
            "--drawer",
            "personal",
            "--personal",
        ][..],
    ] {
        let added = sandbox.kioku(args).run()?;
        assert_eq!(added.code, 0, "{added:?}");
    }
    sandbox.save("ana", "lesson", "Home note", "sigma home body")?;
    let in_app = sandbox
        .kioku(&["save", "--kind", "lesson", "App note", "sigma app body"])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(in_app.code, 0, "{in_app:?}");
    for (title, body) in [
        ("Private sigma", "sigma private body"),
        ("Tau", "tau only private"),
    ] {
        let saved = sandbox
            .kioku(&[
                "save", "--drawer", "personal", "--kind", "lesson", title, body,
            ])
            .agent("pat")
            .run()?;
        assert_eq!(saved.code, 0, "{saved:?}");
    }
    Ok((sandbox, app))
}

// what is outside its drawers is not shown by any command, not even a title.
#[test]
fn a_tied_agent_reads_nothing_outside_its_drawers() -> TestResult {
    let (sandbox, app) = ready()?;
    for args in [
        vec!["show", "1"],
        vec!["show", "3"],
        vec!["history", "1"],
        vec!["search", "--drawer", "home", "sigma"],
        vec!["search", "--drawer", "personal", "sigma"],
    ] {
        let out = sandbox.kioku(&args).agent("tia").dir(&app).run()?;
        assert_eq!(out.code, 1, "{args:?} {out:?}");
        for secret in [
            "Home note",
            "sigma home body",
            "Private sigma",
            "sigma private body",
        ] {
            assert!(
                !out.all().contains(secret),
                "{args:?} leaked {secret}: {out:?}"
            );
        }
    }
    let own = sandbox.kioku(&["show", "2"]).agent("tia").run()?;
    assert_eq!(own.code, 0, "{own:?}");
    assert!(own.stdout.contains("sigma app body"), "{own:?}");
    Ok(())
}

// a search by default and a search of every drawer find only its drawers, and say nothing of the personal drawer
// when the agent is not tied to it.
#[test]
fn a_tied_agent_searches_only_its_drawers() -> TestResult {
    let (sandbox, app) = ready()?;
    for search in [vec!["search", "sigma"], vec!["search", "--all", "sigma"]] {
        let found = sandbox.kioku(&search).agent("tia").dir(&app).run()?;
        assert_eq!(numbers(&found), [2], "{search:?} {found:?}");
        assert!(!found.all().contains("Home note"), "{found:?}");
    }
    let nothing = sandbox
        .kioku(&["search", "tau"])
        .agent("tia")
        .dir(&app)
        .run()?;
    assert!(nothing.stdout.contains("nothing found"), "{nothing:?}");
    assert!(!nothing.all().contains("personal drawer"), "{nothing:?}");
    Ok(())
}

// the personal drawer is its own only when it is on the list of the agent; every search of all the drawers still
// leaves it out.
#[test]
fn the_personal_drawer_is_for_a_tied_agent_only_when_it_is_on_its_list() -> TestResult {
    let (sandbox, app) = ready()?;
    let own = sandbox
        .kioku(&["search", "--drawer", "personal", "sigma"])
        .agent("pia")
        .dir(&app)
        .run()?;
    assert_eq!(numbers(&own), [3], "{own:?}");
    let shown = sandbox.kioku(&["show", "3"]).agent("pia").run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    let all = sandbox
        .kioku(&["search", "--all", "sigma"])
        .agent("pia")
        .dir(&app)
        .run()?;
    assert_eq!(numbers(&all), [2], "{all:?}");
    let hint = sandbox
        .kioku(&["search", "tau"])
        .agent("pia")
        .dir(&app)
        .run()?;
    assert!(hint.stdout.contains("1 in the personal drawer"), "{hint:?}");
    let outside = sandbox.kioku(&["show", "1"]).agent("pia").run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    Ok(())
}

// it writes in its drawers, and every way of writing outside them is refused with nothing left saved.
#[test]
fn a_tied_agent_writes_only_in_its_drawers() -> TestResult {
    let (sandbox, app) = ready()?;
    let count = |sandbox: &Sandbox| -> Result<i64, Box<dyn std::error::Error>> {
        Ok(sandbox
            .raw()?
            .query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?)
    };
    let before = count(&sandbox)?;
    for args in [
        vec![
            "save",
            "--drawer",
            "home",
            "--kind",
            "lesson",
            "Outside",
            "sigma outside body",
        ],
        vec![
            "supersede",
            "1",
            "--reason",
            "Outside",
            "--",
            "Outside",
            "sigma outside body",
        ],
        vec!["adopt", "1"],
        vec!["link", "2", "1"],
    ] {
        let refused = sandbox.kioku(&args).agent("tia").dir(&app).run()?;
        assert_eq!(refused.code, 1, "{args:?} {refused:?}");
    }
    assert_eq!(count(&sandbox)?, before);
    let mine = sandbox
        .kioku(&["save", "--kind", "lesson", "Mine", "sigma mine body"])
        .agent("tia")
        .dir(&app)
        .run()?;
    assert!(mine.stdout.starts_with("saved #5 | drawer app"), "{mine:?}");
    Ok(())
}
