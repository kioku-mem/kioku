//! Rules about drawers, checked by running the executable.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use std::path::Path;

fn add_app(sandbox: &Sandbox) -> TestResult {
    let added = sandbox
        .kioku(&["admin", "drawer", "add", "app", "--path", "projects/app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    std::fs::create_dir_all(sandbox.house().join("projects/app/src"))?;
    Ok(())
}

fn save_in(
    sandbox: &Sandbox,
    dir: &Path,
    extra: &[&str],
) -> Result<harness::Out, Box<dyn std::error::Error>> {
    let mut args = vec!["save"];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["--kind", "lesson", "A title", "A body"]);
    sandbox.kioku(&args).dir(dir).agent("ana").run()
}

// a drawer path is relative to the house and clean; the database refuses a bad one.
#[test]
fn a_drawer_path_must_be_clean_and_unique() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    add_app(&sandbox)?;
    for path in [
        "../up", "/abs", "a/", "a//b", "./a", "a/./b", "a/../b", ".", "",
    ] {
        let out = sandbox
            .kioku(&["admin", "drawer", "add", "x", "--path", path])
            .run()?;
        assert_ne!(out.code, 0, "path {path:?} was accepted");
    }
    let same = sandbox
        .kioku(&["admin", "drawer", "add", "dup", "--path", "projects/app"])
        .run()?;
    assert_eq!(same.code, 1, "{same:?}");
    assert!(same.stderr.contains("app"), "{same:?}");
    Ok(())
}

// ids have no capitals or spaces; a drawer is found by id or alias and never guessed.
#[test]
fn a_drawer_id_has_no_capitals_or_spaces_and_an_alias_works_like_the_id() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    add_app(&sandbox)?;
    for id in ["App2", "my app", "-x", ""] {
        let out = sandbox
            .kioku(&["admin", "drawer", "add", id, "--path", "p2"])
            .run()?;
        assert_ne!(out.code, 0, "id {id:?} was accepted");
    }
    let alias = sandbox
        .kioku(&["admin", "drawer", "alias", "app", "application"])
        .run()?;
    assert_eq!(alias.code, 0, "{alias:?}");
    let by_alias = save_in(&sandbox, &sandbox.outside(), &["--drawer", "application"])?;
    assert!(by_alias.stdout.contains("drawer app"), "{by_alias:?}");
    let by_id = save_in(&sandbox, &sandbox.outside(), &["--drawer", "app"])?;
    assert!(by_id.stdout.contains("drawer app"), "{by_id:?}");
    let listed = sandbox.kioku(&["admin", "drawer", "list"]).run()?;
    assert!(listed.stdout.contains("application"), "{listed:?}");
    let taken = sandbox
        .kioku(&["admin", "drawer", "alias", "home", "application"])
        .run()?;
    assert_eq!(taken.code, 1, "{taken:?}");
    let id_as_alias = sandbox
        .kioku(&["admin", "drawer", "alias", "home", "app"])
        .run()?;
    assert_eq!(id_as_alias.code, 1, "{id_as_alias:?}");
    Ok(())
}

#[test]
fn a_similar_name_does_not_fall_into_another_drawer_and_creates_nothing() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    add_app(&sandbox)?;
    for name in ["ap", "appp", "App", " app", "app ", "ap p"] {
        let out = save_in(&sandbox, &sandbox.house(), &["--drawer", name])?;
        assert_eq!(out.code, 1, "{name:?} {out:?}");
    }
    let listed = sandbox.kioku(&["admin", "drawer", "list"]).run()?;
    assert_eq!(listed.stdout.lines().count(), 3, "{listed:?}");
    let raw = rusqlite::Connection::open(sandbox.database())?;
    let count: i64 = raw.query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?;
    assert_eq!(count, 0);
    Ok(())
}

// the drawer comes from where the caller is.
#[test]
fn the_default_drawer_comes_from_the_folder() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    add_app(&sandbox)?;
    let root = save_in(&sandbox, &sandbox.house(), &[])?;
    assert!(root.stdout.contains("drawer home"), "{root:?}");
    let app = save_in(&sandbox, &sandbox.house().join("projects/app"), &[])?;
    assert!(app.stdout.contains("drawer app"), "{app:?}");
    let sub = save_in(&sandbox, &sandbox.house().join("projects/app/src"), &[])?;
    assert!(sub.stdout.contains("drawer app"), "{sub:?}");
    let loose = sandbox.house().join("projects/loose");
    std::fs::create_dir_all(&loose)?;
    let nobody = save_in(&sandbox, &loose, &[])?;
    assert_eq!(nobody.code, 1, "{nobody:?}");
    assert!(nobody.stderr.contains("--drawer"), "{nobody:?}");
    let outside = save_in(&sandbox, &sandbox.outside(), &[])?;
    assert_eq!(outside.code, 1, "{outside:?}");
    assert!(outside.stderr.contains("--drawer"), "{outside:?}");
    Ok(())
}

#[test]
fn inside_a_repository_the_drawer_is_the_one_of_its_root() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    add_app(&sandbox)?;
    sandbox.git(&sandbox.house().join("projects/app"), &["init", "-q"])?;
    let sub = save_in(&sandbox, &sandbox.house().join("projects/app/src"), &[])?;
    assert_eq!(sub.code, 0, "{sub:?}");
    assert!(sub.stdout.contains("drawer app"), "{sub:?}");
    Ok(())
}

#[test]
fn a_drawer_that_does_not_exist_is_neither_guessed_nor_created() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let out = save_in(&sandbox, &sandbox.house(), &["--drawer", "nowhere"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let listed = sandbox.kioku(&["admin", "drawer", "list"]).run()?;
    assert!(!listed.stdout.contains("nowhere"));
    Ok(())
}

// only the owner closes the list of drawers.
#[test]
fn an_agent_does_not_add_drawers_or_aliases() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    for args in [
        &["admin", "drawer", "add", "mine", "--path", "mine"][..],
        &["admin", "drawer", "alias", "home", "mine"][..],
    ] {
        let out = sandbox.kioku(args).agent("ana").run()?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stderr.contains("owner"), "{out:?}");
    }
    let listed = sandbox.kioku(&["admin", "drawer", "list"]).run()?;
    assert!(!listed.stdout.contains("mine"));
    Ok(())
}

#[test]
fn an_agent_tied_to_a_drawer_writes_only_there() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;
    add_app(&sandbox)?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tied", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let own = sandbox
        .kioku(&["save", "--drawer", "app", "--kind", "lesson", "T", "B"])
        .agent("tied")
        .run()?;
    assert_eq!(own.code, 0, "{own:?}");
    let other = sandbox
        .kioku(&["save", "--drawer", "home", "--kind", "lesson", "T", "B"])
        .agent("tied")
        .run()?;
    assert_eq!(other.code, 1, "{other:?}");
    let missing = sandbox
        .kioku(&["admin", "agent", "add", "bad", "--drawer", "nowhere"])
        .run()?;
    assert_eq!(missing.code, 1, "{missing:?}");
    Ok(())
}

#[test]
fn only_the_owner_and_allowed_agents_write_in_the_personal_drawer() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let allowed = sandbox
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(allowed.code, 0, "{allowed:?}");
    let personal = ["save", "--drawer", "personal", "--kind", "lesson", "T", "B"];
    let denied = sandbox.kioku(&personal).agent("ana").run()?;
    assert_eq!(denied.code, 1, "{denied:?}");
    for name in ["pat", "kai"] {
        let ok = sandbox.kioku(&personal).agent(name).past_the_door()?;
        assert_eq!(ok.code, 0, "{name} {ok:?}");
    }
    Ok(())
}
