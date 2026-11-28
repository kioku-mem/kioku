//! Drawers with more than one folder, checked by running the executable.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::path::Path;

fn owner(sandbox: &Sandbox, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox.kioku(args).run()
}

fn as_agent(
    sandbox: &Sandbox,
    agent: &str,
    dir: &Path,
    args: &[&str],
) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox.kioku(args).agent(agent).dir(dir).run()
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

fn folders_in_the_database(sandbox: &Sandbox) -> Result<String, Box<dyn std::error::Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT coalesce(group_concat(drawer || '=' || path, ';'), '') FROM (SELECT * FROM drawer_folder ORDER BY path)",
        [],
        |row| row.get(0),
    )?)
}

// a folder is given absolute or relative to the house and is kept relative to the house.
#[test]
fn a_folder_is_given_absolute_or_relative_and_kept_relative() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    std::fs::create_dir_all(sandbox.house().join("projects/extra"))?;
    std::fs::create_dir_all(sandbox.house().join("misc/x"))?;
    let relative = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "app", "projects/extra"],
    )?;
    assert_eq!(relative.code, 0, "{relative:?}");
    assert_eq!(
        relative.stdout,
        "added folder projects/extra | drawer app\n"
    );
    let absolute_path = sandbox.house().join("misc/x");
    let absolute = owner(
        &sandbox,
        &[
            "admin",
            "drawer",
            "folder",
            "add",
            "dos",
            &absolute_path.to_string_lossy(),
        ],
    )?;
    assert_eq!(absolute.code, 0, "{absolute:?}");
    assert_eq!(absolute.stdout, "added folder misc/x | drawer dos\n");
    assert_eq!(
        folders_in_the_database(&sandbox)?,
        "dos=misc/x;app=projects/extra"
    );
    // a folder that does not exist yet is allowed, like the root of a drawer
    let later = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "dos", "misc/later"],
    )?;
    assert_eq!(later.code, 0, "{later:?}");
    Ok(())
}

// the folders are listed, all of them or the ones of a drawer, and one is taken away.
#[test]
fn the_folders_are_listed_and_taken_away() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let listed = owner(&sandbox, &["admin", "drawer", "folder", "list"])?;
    assert_eq!(
        (listed.code, listed.stdout.as_str()),
        (0, "no extra folders\n")
    );
    for (drawer, path) in [
        ("app", "projects/extra"),
        ("dos", "misc/x"),
        ("dos", "misc/a"),
    ] {
        let added = owner(
            &sandbox,
            &["admin", "drawer", "folder", "add", drawer, path],
        )?;
        assert_eq!(added.code, 0, "{added:?}");
    }
    let all = owner(&sandbox, &["admin", "drawer", "folder", "list"])?;
    assert_eq!(
        all.stdout,
        "misc/a | drawer dos\nmisc/x | drawer dos\nprojects/extra | drawer app\n"
    );
    let one = owner(&sandbox, &["admin", "drawer", "folder", "list", "app"])?;
    assert_eq!(one.stdout, "projects/extra | drawer app\n");
    let none = owner(&sandbox, &["admin", "drawer", "folder", "list", "home"])?;
    assert_eq!(none.stdout, "no extra folders\n");
    let unknown = owner(&sandbox, &["admin", "drawer", "folder", "list", "nowhere"])?;
    assert_eq!(unknown.code, 1, "{unknown:?}");
    assert!(unknown.stderr.contains("nowhere"), "{unknown:?}");
    let removed = owner(
        &sandbox,
        &["admin", "drawer", "folder", "remove", "dos", "misc/x"],
    )?;
    assert_eq!(removed.stdout, "removed folder misc/x | drawer dos\n");
    assert_eq!(
        folders_in_the_database(&sandbox)?,
        "dos=misc/a;app=projects/extra"
    );
    let before = folders_in_the_database(&sandbox)?;
    for (drawer, path, named) in [
        ("app", "misc/a", "app"),
        ("dos", "projects/extra", "dos"),
        ("dos", "misc/none", "dos"),
    ] {
        let refused = owner(
            &sandbox,
            &["admin", "drawer", "folder", "remove", drawer, path],
        )?;
        assert_eq!(refused.code, 1, "{refused:?}");
        assert!(refused.stderr.contains(named), "{refused:?}");
    }
    assert_eq!(folders_in_the_database(&sandbox)?, before);
    Ok(())
}

// from an extra folder, every command that finds its drawer from where it runs works in that drawer.
#[test]
fn from_an_extra_folder_the_commands_work_in_its_drawer() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let extra = sandbox.house().join("projects/extra");
    std::fs::create_dir_all(&extra)?;
    let without = as_agent(&sandbox, "ana", &extra, &["open", "--why", "x", "Not yet"])?;
    assert_eq!(without.code, 1, "{without:?}");
    assert!(without.stderr.contains("--drawer"), "{without:?}");
    let added = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "app", "projects/extra"],
    )?;
    assert_eq!(added.code, 0, "{added:?}");
    let opened = as_agent(
        &sandbox,
        "ana",
        &extra,
        &["open", "--why", "x", "From the extra folder"],
    )?;
    assert_eq!(opened.code, 0, "{opened:?}");
    assert!(opened.stdout.contains("drawer app"), "{opened:?}");
    let task = opened
        .stdout
        .split_whitespace()
        .nth(1)
        .ok_or("no task id")?
        .to_owned();
    let taken = as_agent(&sandbox, "ana", &extra, &["take", &task])?;
    assert_eq!(taken.code, 0, "{taken:?}");
    let saved = as_agent(
        &sandbox,
        "ana",
        &extra,
        &["save", "--kind", "lesson", "Folder title", "folder quartz"],
    )?;
    assert!(saved.stdout.contains("drawer app"), "{saved:?}");
    let jotted = as_agent(&sandbox, "ana", &extra, &["jot", "A jot from the folder"])?;
    assert!(jotted.stdout.contains("drawer app"), "{jotted:?}");
    let found = as_agent(&sandbox, "ana", &extra, &["search", "quartz"])?;
    assert_eq!(found.code, 0, "{found:?}");
    assert!(found.stdout.contains("drawer app"), "{found:?}");
    assert!(found.stdout.contains("Folder title"), "{found:?}");
    let shown = as_agent(&sandbox, "ana", &extra, &["show", "1"])?;
    assert_eq!(shown.code, 0, "{shown:?}");
    let listed = as_agent(&sandbox, "ana", &extra, &["list"])?;
    assert!(listed.stdout.starts_with("drawer app:"), "{listed:?}");
    assert!(listed.stdout.contains(&task), "{listed:?}");
    Ok(())
}

// the root of a repository can be a folder, and from inside it the drawer is known.
#[test]
fn the_root_of_a_repository_is_a_folder_and_so_is_every_place_inside_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let repo = sandbox.house().join("misc/repo");
    std::fs::create_dir_all(repo.join("src/deep"))?;
    sandbox.git(&repo, &["init", "-q"])?;
    let added = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "dos", "misc/repo"],
    )?;
    assert_eq!(added.code, 0, "{added:?}");
    let places = [
        (repo.clone(), "Dig the well"),
        (repo.join("src"), "Paint the fence"),
        (repo.join("src/deep"), "Mend the roof"),
    ];
    for (dir, title) in places {
        let opened = as_agent(&sandbox, "ana", &dir, &["open", "--why", "x", title])?;
        assert!(opened.stdout.contains("drawer dos"), "{dir:?} {opened:?}");
        let listed = as_agent(&sandbox, "ana", &dir, &["list"])?;
        assert!(listed.stdout.starts_with("drawer dos:"), "{listed:?}");
    }
    // inside the repository, a folder that is not its root is not a folder
    let inner = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "dos", "misc/repo/src"],
    )?;
    assert_eq!(inner.code, 1, "{inner:?}");
    assert!(inner.stderr.contains("repository"), "{inner:?}");
    assert!(inner.stderr.contains("misc/repo"), "{inner:?}");
    Ok(())
}

// what is refused leaves nothing written.
#[test]
fn a_folder_that_cannot_be_given_is_refused_and_nothing_is_written() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let first = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "app", "projects/extra"],
    )?;
    assert_eq!(first.code, 0, "{first:?}");
    let drawers = || -> Result<String, Box<dyn std::error::Error>> {
        Ok(sandbox.raw()?.query_row(
            "SELECT group_concat(id || '~' || coalesce(path, ''), ';') FROM drawer",
            [],
            |row| row.get(0),
        )?)
    };
    let before = (folders_in_the_database(&sandbox)?, drawers()?);
    let outside = sandbox.outside().join("somewhere");
    let outside_text = outside.to_string_lossy().into_owned();
    let repo = sandbox.house().join("misc/repo");
    std::fs::create_dir_all(repo.join("deep"))?;
    sandbox.git(&repo, &["init", "-q"])?;
    let cases: Vec<(Vec<&str>, i32, &str)> = vec![
        (vec!["dos", &outside_text], 1, "outside"),
        (vec!["dos", "projects/extra"], 1, "app"),
        (vec!["app", "projects/extra"], 1, "already"),
        (vec!["dos", "projects/app"], 1, "app"),
        (vec!["app", "projects/app"], 1, "app"),
        (vec!["dos", "."], 1, "home"),
        (vec!["dos", "misc/repo/deep"], 1, "repository"),
        (vec!["dos", "misc/repo/deep"], 1, "misc/repo"),
        (vec!["personal", "misc/p"], 1, "personal"),
        (vec!["nowhere", "misc/q"], 1, "nowhere"),
        (vec!["dos", "../up"], 2, "invalid"),
        (vec!["dos", "a//b"], 2, "invalid"),
        (vec!["dos", "a/"], 2, "invalid"),
        (vec!["dos", ""], 2, "invalid"),
        (vec!["dos", "/abs//x"], 2, "invalid"),
        (vec!["dos"], 2, "usage"),
    ];
    for (args, code, said) in cases {
        let mut full = vec!["admin", "drawer", "folder", "add"];
        full.extend(&args);
        let out = owner(&sandbox, &full)?;
        assert_eq!(out.code, code, "{full:?} {out:?}");
        assert!(out.stderr.contains(said), "{full:?} {out:?}");
        assert_eq!(
            (folders_in_the_database(&sandbox)?, drawers()?),
            before,
            "{full:?}"
        );
    }
    let bare = owner(&sandbox, &["admin", "drawer", "folder"])?;
    assert_eq!(bare.code, 2, "{bare:?}");
    let house_root = sandbox.house();
    let root = owner(
        &sandbox,
        &[
            "admin",
            "drawer",
            "folder",
            "add",
            "dos",
            &house_root.to_string_lossy(),
        ],
    )?;
    assert_eq!(root.code, 1, "{root:?}");
    assert!(root.stderr.contains("home"), "{root:?}");
    Ok(())
}

// the alias of a drawer works where the drawer is asked for.
#[test]
fn a_folder_is_given_to_a_drawer_by_its_alias() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let alias = owner(&sandbox, &["admin", "drawer", "alias", "dos", "second"])?;
    assert_eq!(alias.code, 0, "{alias:?}");
    let added = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "second", "misc/x"],
    )?;
    assert_eq!(added.stdout, "added folder misc/x | drawer dos\n");
    let removed = owner(
        &sandbox,
        &["admin", "drawer", "folder", "remove", "second", "misc/x"],
    )?;
    assert_eq!(removed.stdout, "removed folder misc/x | drawer dos\n");
    Ok(())
}

// only the owner gives and takes folders.
#[test]
fn only_the_owner_gives_and_takes_folders() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let added = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "app", "projects/extra"],
    )?;
    assert_eq!(added.code, 0, "{added:?}");
    let before = folders_in_the_database(&sandbox)?;
    for agent in ["ana", "wil", "tia"] {
        for args in [
            &["admin", "drawer", "folder", "add", "app", "misc/z"][..],
            &[
                "admin",
                "drawer",
                "folder",
                "remove",
                "app",
                "projects/extra",
            ][..],
            &["admin", "drawer", "folder", "list"][..],
        ] {
            let out = as_agent(&sandbox, agent, &sandbox.house(), args)?;
            assert_eq!(out.code, 1, "{agent} {args:?} {out:?}");
            assert!(out.stderr.contains("owner"), "{agent} {args:?} {out:?}");
        }
    }
    assert_eq!(folders_in_the_database(&sandbox)?, before);
    Ok(())
}

// an agent tied to a drawer reaches the folders of that drawer and no others.
#[test]
fn a_tied_agent_does_not_reach_the_folder_of_another_drawer() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    for (drawer, path) in [("app", "projects/extra"), ("dos", "misc/x")] {
        std::fs::create_dir_all(sandbox.house().join(path))?;
        let added = owner(
            &sandbox,
            &["admin", "drawer", "folder", "add", drawer, path],
        )?;
        assert_eq!(added.code, 0, "{added:?}");
    }
    let own = as_agent(
        &sandbox,
        "tia",
        &sandbox.house().join("projects/extra"),
        &["open", "--why", "x", "Tied from an extra folder"],
    )?;
    assert_eq!(own.code, 0, "{own:?}");
    assert!(own.stdout.contains("drawer app"), "{own:?}");
    let foreign = as_agent(
        &sandbox,
        "tia",
        &sandbox.house().join("misc/x"),
        &["open", "--why", "x", "Tied to the wrong folder"],
    )?;
    assert_eq!(foreign.code, 1, "{foreign:?}");
    let listed = as_agent(&sandbox, "tia", &sandbox.house().join("misc/x"), &["list"])?;
    assert_eq!(listed.code, 1, "{listed:?}");
    Ok(())
}

// after the folder is taken away the drawer is no longer known from it, and what was written stays.
#[test]
fn a_folder_taken_away_no_longer_says_its_drawer() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let extra = sandbox.house().join("projects/extra");
    std::fs::create_dir_all(&extra)?;
    let added = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "app", "projects/extra"],
    )?;
    assert_eq!(added.code, 0, "{added:?}");
    let opened = as_agent(
        &sandbox,
        "ana",
        &extra,
        &["open", "--why", "x", "Kept after the folder goes"],
    )?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let removed = owner(
        &sandbox,
        &[
            "admin",
            "drawer",
            "folder",
            "remove",
            "app",
            "projects/extra",
        ],
    )?;
    assert_eq!(removed.code, 0, "{removed:?}");
    let after = as_agent(
        &sandbox,
        "ana",
        &extra,
        &["open", "--why", "x", "After the folder went"],
    )?;
    assert_eq!(after.code, 1, "{after:?}");
    assert!(after.stderr.contains("--drawer"), "{after:?}");
    let kept = as_agent(
        &sandbox,
        "ana",
        &sandbox.house(),
        &["list", "--drawer", "app"],
    )?;
    assert!(
        kept.stdout.contains("Kept after the folder goes"),
        "{kept:?}"
    );
    Ok(())
}

// the root of a new drawer is not a folder that another drawer already has.
#[test]
fn a_new_drawer_cannot_be_rooted_in_a_folder_of_another() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let added = owner(
        &sandbox,
        &["admin", "drawer", "folder", "add", "app", "projects/extra"],
    )?;
    assert_eq!(added.code, 0, "{added:?}");
    let clash = owner(
        &sandbox,
        &["admin", "drawer", "add", "newd", "--path", "projects/extra"],
    )?;
    assert_eq!(clash.code, 1, "{clash:?}");
    assert!(clash.stderr.contains("projects/extra"), "{clash:?}");
    assert!(clash.stderr.contains("app"), "{clash:?}");
    let listed = owner(&sandbox, &["admin", "drawer", "list"])?;
    assert!(!listed.stdout.contains("newd"), "{listed:?}");
    Ok(())
}
