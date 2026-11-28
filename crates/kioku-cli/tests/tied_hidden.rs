//! An agent tied to some drawers does not know that the others exist: naming one that is not on its list, by its id,
//! by an alias, as the house or the personal drawer, or one that is not there at all, is answered as a drawer that
//! does not exist, in every command that writes and in every command that reads. From a folder it is told how to go
//! on without being told a name.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use std::path::PathBuf;
use tasks::{count, run, said};

struct World {
    sandbox: Sandbox,
    app: PathBuf,
    shop: PathBuf,
}

/// A house with the drawers `app` and `shop` (long name `The corner shop`, alias `tienda`), the owner `pat`, the
/// agent `bo` who is not tied, `tia` tied to `app`, and `tix` tied to `app` and allowed in the personal drawer.
fn world() -> Result<World, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let app = sandbox.add_drawer("app", "projects/app")?;
    let shop = sandbox.add_drawer("shop", "projects/shop")?;
    for args in [
        &["admin", "drawer", "name", "shop", "The corner shop"][..],
        &["admin", "drawer", "alias", "shop", "tienda"][..],
        &["admin", "agent", "add", "tia", "--drawer", "app"][..],
        &[
            "admin",
            "agent",
            "add",
            "tix",
            "--drawer",
            "app",
            "--personal",
        ][..],
    ] {
        said(&sandbox, "pat", 0, args)?;
    }
    Ok(World { sandbox, app, shop })
}

/// What a refusal must not change.
fn written(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    count(
        sandbox,
        "SELECT (SELECT count(*) FROM memory) + (SELECT count(*) FROM jot) + (SELECT count(*) FROM task) + \
         (SELECT count(*) FROM event) + (SELECT coalesce(sum(length(coalesce(description, ''))), 0) FROM drawer)",
    )
}

fn args_for<'a>(kind: &'a str, drawer: &'a str) -> Vec<&'a str> {
    match kind {
        "open" => vec![
            "open",
            "--drawer",
            drawer,
            "--why",
            "x",
            "--",
            "Probe title",
        ],
        "idea" => vec!["open", "--drawer", drawer, "--idea", "Probe idea"],
        "save" => vec![
            "save", "--drawer", drawer, "--kind", "lesson", "--", "Probe", "body",
        ],
        "jot" => vec!["jot", "--drawer", drawer, "probe jot"],
        "describe" => vec!["describe", "--drawer", drawer, "Probe description"],
        "list" => vec!["list", "--drawer", drawer],
        "search" => vec!["search", "--drawer", drawer, "probe"],
        _ => vec!["idle", "--drawer", drawer, "--no-mark"],
    }
}

const KINDS: [&str; 8] = [
    "open", "idea", "save", "jot", "describe", "list", "search", "idle",
];

fn assert_hidden(out: &Out, said_name: &str, args: &[&str]) {
    let text = out.stderr.as_str();
    assert_eq!(out.code, 1, "{args:?} {out:?}");
    assert!(
        text.contains(&format!("unknown drawer '{said_name}'")),
        "{args:?} {out:?}"
    );
    for word in ["tied", "cannot write"] {
        assert!(!text.contains(word), "{args:?} says {word}: {out:?}");
    }
    for name in ["shop", "tienda", "corner", "Home", "home"] {
        if !said_name.contains(name) {
            assert!(!text.contains(name), "{args:?} leaks {name}: {out:?}");
        }
    }
}

// every command that names a drawer outside the list answers alike: the drawer does not exist, and the drawers the
// agent sees are listed, which for a tied agent is its own and nothing else.
#[test]
fn naming_a_drawer_outside_the_list_is_naming_a_drawer_that_does_not_exist() -> TestResult {
    let w = world()?;
    for drawer in ["zzz", "shop", "tienda", "home", "personal"] {
        for kind in KINDS {
            let args = args_for(kind, drawer);
            let before = written(&w.sandbox)?;
            let out = w.sandbox.kioku(&args).agent("tia").dir(&w.app).run()?;
            assert_hidden(&out, drawer, &args);
            assert!(
                out.stderr.trim_end().ends_with("app"),
                "the list of the drawers it sees: {args:?} {out:?}"
            );
            assert_eq!(written(&w.sandbox)?, before, "{args:?} wrote something");
        }
    }
    Ok(())
}

// the agent that is tied and also allowed in the personal drawer gets the same answer when it names the personal
// drawer without having it on its list, also when it writes.
#[test]
fn the_personal_drawer_outside_the_list_does_not_exist_for_a_tied_agent_that_is_allowed_in_it()
-> TestResult {
    let w = world()?;
    for kind in KINDS {
        let args = args_for(kind, "personal");
        let before = written(&w.sandbox)?;
        let out = w.sandbox.kioku(&args).agent("tix").dir(&w.app).run()?;
        assert_hidden(&out, "personal", &args);
        assert_eq!(written(&w.sandbox)?, before, "{args:?} wrote something");
    }
    Ok(())
}

// from the folder of another drawer, with no --drawer, the answer says the agent is tied and how to go on, and
// names no drawer.
#[test]
fn from_the_folder_of_another_drawer_the_answer_names_the_way_and_no_drawer() -> TestResult {
    let w = world()?;
    let cases: [&[&str]; 4] = [
        &["open", "--why", "x", "--", "Folder probe"],
        &["open", "--idea", "Folder idea"],
        &["save", "--kind", "lesson", "--", "Folder probe", "body"],
        &["jot", "folder jot"],
    ];
    for args in cases {
        let before = written(&w.sandbox)?;
        let out = w.sandbox.kioku(args).agent("tia").dir(&w.shop).run()?;
        assert_eq!(out.code, 1, "{args:?} {out:?}");
        assert!(out.stderr.contains("tied"), "{args:?} {out:?}");
        assert!(out.stderr.contains("--drawer"), "{args:?} {out:?}");
        for name in ["shop", "tienda", "corner", "Home"] {
            assert!(!out.stderr.contains(name), "{args:?} leaks {name}: {out:?}");
        }
        assert_eq!(written(&w.sandbox)?, before, "{args:?} wrote something");
    }
    Ok(())
}

// what the tie allows: its own drawer, named from the folder of another one.
#[test]
fn a_tied_agent_writes_in_its_own_drawer_from_any_folder() -> TestResult {
    let w = world()?;
    let out = w
        .sandbox
        .kioku(&[
            "open",
            "--drawer",
            "app",
            "--why",
            "x",
            "--",
            "From the shop folder",
        ])
        .agent("tia")
        .dir(&w.shop)
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("drawer app"), "{out:?}");
    Ok(())
}

// an agent that is not tied is told the same thing about a drawer that does not exist, and sees every drawer in the
// list; the answer to a drawer outside the list is only for the tied.
#[test]
fn an_agent_that_is_not_tied_gets_the_list_of_every_drawer() -> TestResult {
    let w = world()?;
    let out = run(&w.sandbox, "bo", &["list", "--drawer", "zzz"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("unknown drawer 'zzz'"), "{out:?}");
    for id in ["home", "app", "shop", "personal"] {
        assert!(out.stderr.contains(id), "{id} is a drawer it sees: {out:?}");
    }
    Ok(())
}
