//! The drawer of the caller is the nearest drawer folder at or above the folder it stands in, inside a repository or
//! not; where there is none, the folder of the caller is the root of its repository, as it always was.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hook;

use harness::{Sandbox, TestResult, numbers};
use std::error::Error;
use std::path::{Path, PathBuf};

const NO_DRAWER: &str = "no drawer here | pass --drawer <id> to open one";

/// A house with the owner `pat` and the agent `ana`.
fn house() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    Ok(sandbox)
}

/// A folder of the house, made when it does not exist.
fn folder(sandbox: &Sandbox, path: &str) -> Result<PathBuf, Box<dyn Error>> {
    let dir = sandbox.house().join(path);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// One repository that holds the whole house, split into the drawers `web` and `api` by folder.
fn big_project() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = house()?;
    sandbox.git(&sandbox.house(), &["init", "-q"])?;
    sandbox.add_drawer("web", "apps/web")?;
    sandbox.add_drawer("api", "apps/api")?;
    for path in ["apps/web/src", "apps/api/src", "libs/pagos"] {
        folder(&sandbox, path)?;
    }
    Ok(sandbox)
}

/// The line of `kioku brief` that names the drawer (the one after the health line), as `ana` in `dir`.
fn opening(sandbox: &Sandbox, dir: &Path) -> Result<String, Box<dyn Error>> {
    let out = sandbox.kioku(&["brief"]).agent("ana").dir(dir).run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(out
        .stdout
        .lines()
        .skip_while(|line| line.starts_with("new house | "))
        .nth(1)
        .unwrap_or_default()
        .to_owned())
}

// a subfolder of a drawer inside a repository is in that drawer and says which folder it found; a folder of the
// repository that no drawer holds stays in the drawer of the house.
#[test]
fn a_subfolder_of_a_drawer_inside_a_repository_is_in_that_drawer() -> TestResult {
    let sandbox = big_project()?;
    let web = opening(&sandbox, &sandbox.house().join("apps/web/src"))?;
    assert!(
        web.starts_with("drawer web (from the folder apps/web) | "),
        "{web}"
    );
    let api = opening(&sandbox, &sandbox.house().join("apps/api/src"))?;
    assert!(
        api.starts_with("drawer api (from the folder apps/api) | "),
        "{api}"
    );
    let libs = opening(&sandbox, &sandbox.house().join("libs/pagos"))?;
    assert!(
        libs.starts_with("drawer home (from the root of the house) | "),
        "{libs}"
    );
    Ok(())
}

// without git, a subfolder of a drawer is in that drawer, and a sibling folder that no drawer holds is nobody's.
#[test]
fn a_subfolder_of_a_drawer_without_git_is_in_that_drawer() -> TestResult {
    let sandbox = house()?;
    sandbox.add_drawer("acme", "clients/acme")?;
    let invoices = folder(&sandbox, "clients/acme/invoices")?;
    let sibling = folder(&sandbox, "clients/other")?;
    let inside = opening(&sandbox, &invoices)?;
    assert!(
        inside.starts_with("drawer acme (from the folder clients/acme) | "),
        "{inside}"
    );
    assert_eq!(opening(&sandbox, &sibling)?, NO_DRAWER);
    let opened = sandbox
        .kioku(&[
            "open",
            "--why",
            "Because it is needed",
            "--",
            "Send the bill",
        ])
        .agent("ana")
        .dir(&invoices)
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    assert!(opened.stdout.contains("drawer acme"), "{opened:?}");
    let refused = sandbox
        .kioku(&["open", "--why", "Because it is needed", "--", "Lost bill"])
        .agent("ana")
        .dir(&sibling)
        .run()?;
    assert_ne!(refused.code, 0, "{refused:?}");
    assert!(
        refused
            .stderr
            .contains("cannot tell which drawer this folder belongs to"),
        "{refused:?}"
    );
    Ok(())
}

// when two drawers hold the folder, the deepest one wins.
#[test]
fn the_deepest_drawer_wins() -> TestResult {
    let sandbox = house()?;
    sandbox.add_drawer("big", "area")?;
    sandbox.add_drawer("small", "area/part")?;
    let inner = folder(&sandbox, "area/part/x")?;
    let outer = folder(&sandbox, "area/y")?;
    let small = opening(&sandbox, &inner)?;
    assert!(
        small.starts_with("drawer small (from the folder area/part) | "),
        "{small}"
    );
    let big = opening(&sandbox, &outer)?;
    assert!(
        big.starts_with("drawer big (from the folder area) | "),
        "{big}"
    );
    Ok(())
}

// a folder that a drawer was given besides its root counts like the root: its subfolders are in the drawer.
#[test]
fn a_subfolder_of_an_extra_folder_is_in_the_drawer() -> TestResult {
    let sandbox = house()?;
    sandbox.add_drawer("app", "projects/app")?;
    let deep = folder(&sandbox, "misc/notes/deep")?;
    let added = sandbox
        .kioku(&["admin", "drawer", "folder", "add", "app", "misc/notes"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let line = opening(&sandbox, &deep)?;
    assert!(
        line.starts_with("drawer app (from the folder misc/notes) | "),
        "{line}"
    );
    Ok(())
}

// a repository that was not added, inside the folder of a drawer, has no drawer: the search stops at its root.
#[test]
fn a_repository_not_added_inside_a_drawer_folder_has_no_drawer() -> TestResult {
    let sandbox = house()?;
    sandbox.add_drawer("acme", "clients/acme")?;
    let repo = folder(&sandbox, "clients/acme/web")?;
    sandbox.git(&repo, &["init", "-q"])?;
    let src = folder(&sandbox, "clients/acme/web/src")?;
    assert_eq!(opening(&sandbox, &repo)?, NO_DRAWER);
    assert_eq!(opening(&sandbox, &src)?, NO_DRAWER);
    let docs = folder(&sandbox, "clients/acme/docs")?;
    let line = opening(&sandbox, &docs)?;
    assert!(line.starts_with("drawer acme (from the folder"), "{line}");
    Ok(())
}

// the root of the house is the drawer `home` and, in a house with a drawer of its own, a folder of the house that no
// drawer holds is nobody's: the search never looks at the root of the house.
#[test]
fn the_root_of_the_house_is_never_searched() -> TestResult {
    let sandbox = house()?;
    sandbox.add_drawer("app", "projects/app")?;
    let plain = folder(&sandbox, "misc/x")?;
    assert_eq!(opening(&sandbox, &plain)?, NO_DRAWER);
    let root = opening(&sandbox, &sandbox.house())?;
    assert!(
        root.starts_with("drawer home (from the root of the house) | "),
        "{root}"
    );
    Ok(())
}

/// `save` as `ana` in `dir`, with a title of its own, past the question of a memory that looks alike.
fn save_in(sandbox: &Sandbox, dir: &Path, title: &str) -> Result<harness::Out, Box<dyn Error>> {
    sandbox
        .kioku(&[
            "save",
            "--kind",
            "lesson",
            "--",
            title,
            &format!("{title}, the body"),
        ])
        .agent("ana")
        .dir(dir)
        .past_the_door()
}

// while the house has no drawer but home and personal, a folder that no drawer holds is home, inside the house or
// outside of it; with a third drawer nothing is guessed again.
#[test]
fn a_house_with_no_other_drawer_puts_every_folder_in_home() -> TestResult {
    let sandbox = house()?;
    let plain = folder(&sandbox, "misc/x")?;
    let outside = sandbox.outside();
    for (dir, title) in [(&plain, "Kept from inside"), (&outside, "Kept from away")] {
        let saved = save_in(&sandbox, dir, title)?;
        assert_eq!(saved.code, 0, "{saved:?}");
        assert!(
            saved.stdout.starts_with("saved #") && saved.stdout.contains(" | drawer home | "),
            "{saved:?}"
        );
    }
    sandbox.add_drawer("app", "projects/app")?;
    for (dir, title) in [(&plain, "Lost from inside"), (&outside, "Lost from away")] {
        let refused = save_in(&sandbox, dir, title)?;
        assert_eq!(refused.code, 1, "{refused:?}");
        assert!(refused.stdout.is_empty(), "{refused:?}");
        assert_eq!(
            refused.stderr,
            "kioku: cannot tell which drawer this folder belongs to; it is never guessed, so pass --drawer <id>\n"
        );
    }
    Ok(())
}

// a command that writes and a command that reads act on the drawer that was found: a search starts in it.
#[test]
fn a_write_and_a_read_use_the_drawer_that_was_found() -> TestResult {
    let sandbox = big_project()?;
    let web = sandbox.house().join("apps/web/src");
    let api = sandbox.house().join("apps/api/src");
    let opened = sandbox
        .kioku(&[
            "open",
            "--why",
            "Because it is needed",
            "--",
            "Fix the button",
        ])
        .agent("ana")
        .dir(&web)
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    assert!(opened.stdout.contains("drawer web"), "{opened:?}");
    let saved = sandbox
        .kioku(&[
            "save",
            "--kind",
            "lesson",
            "--",
            "Pagoda tip",
            "Pagoda body",
        ])
        .agent("ana")
        .dir(&api)
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let found = sandbox
        .kioku(&["search", "pagoda"])
        .agent("ana")
        .dir(&api)
        .run()?;
    assert_eq!(numbers(&found), [1], "{found:?}");
    let elsewhere = sandbox
        .kioku(&["search", "pagoda"])
        .agent("ana")
        .dir(&web)
        .run()?;
    assert_eq!(
        elsewhere.stdout.lines().next(),
        Some("search for \"pagoda\" in the whole house, drawer web weighted"),
        "{elsewhere:?}"
    );
    Ok(())
}

// a hook decides the drawer by the folder of its input, like the commands do.
#[test]
fn a_hook_opens_the_drawer_of_the_folder_of_its_input() -> TestResult {
    let sandbox = big_project()?;
    let web = sandbox.house().join("apps/web/src");
    let out = hook::hook(
        &sandbox,
        Some("ana"),
        &sandbox.outside(),
        hook::start_input(&web).as_bytes(),
    )?;
    let reply = hook::reply(&out)?;
    assert!(
        reply
            .context
            .contains("drawer web (from the folder apps/web) | "),
        "{}",
        reply.context
    );
    Ok(())
}

// the commit of a memory is the head of the repository the caller stands in, even when the drawer is a subfolder.
#[test]
fn the_commit_comes_from_the_repository_of_the_caller() -> TestResult {
    let sandbox = big_project()?;
    sandbox.git(
        &sandbox.house(),
        &["commit", "-q", "--allow-empty", "-m", "first"],
    )?;
    let head = sandbox.git(&sandbox.house(), &["rev-parse", "HEAD"])?;
    let saved = sandbox
        .kioku(&["save", "--kind", "lesson", "--", "From a subfolder", "Body"])
        .agent("ana")
        .dir(&sandbox.house().join("apps/web/src"))
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let shown = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert!(
        shown.stdout.contains(&format!("commit: {head}")),
        "{shown:?}"
    );
    Ok(())
}
