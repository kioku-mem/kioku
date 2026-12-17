//! What the brief says of how it reached the drawer `home` when the house is the one in the home folder of the user, found
//! with no variable and no house above, and has no drawer of a repository: from the root of the house it says so, and from
//! any other folder it says that no drawer holds that folder. Each test starts the executable from outside.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use std::error::Error;
use std::path::Path;

/// A house in the home folder of the user, owned by `uma`, with a folder in it and one outside of it.
fn house_in_user_home() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    let opened = sandbox
        .kioku(&["admin", "init", "--owner", "uma"])
        .home_var(&sandbox.user_home().to_string_lossy())
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    std::fs::create_dir_all(sandbox.user_home().join("notes/2026"))?;
    std::fs::create_dir_all(sandbox.outside().join("work"))?;
    Ok(sandbox)
}

/// The line of `kioku brief` that names the drawer, as the owner in `dir`, with the house found by its place.
fn opening(sandbox: &Sandbox, dir: &Path) -> Result<String, Box<dyn Error>> {
    let out = sandbox
        .kioku(&["brief"])
        .no_home()
        .agent("uma")
        .dir(dir)
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(out
        .stdout
        .lines()
        .skip_while(|line| line.starts_with("new house | "))
        .nth(1)
        .unwrap_or_default()
        .to_owned())
}

// a folder outside the house and a folder of the house that no drawer holds are not the root of the house.
#[test]
fn a_folder_that_no_drawer_holds_is_not_called_the_root() -> TestResult {
    let sandbox = house_in_user_home()?;
    for dir in [
        sandbox.outside().join("work"),
        sandbox.user_home().join("notes/2026"),
    ] {
        let line = opening(&sandbox, &dir)?;
        assert!(
            line.starts_with("drawer home (no drawer holds this folder) | "),
            "{line}"
        );
    }
    Ok(())
}

// the root of the house is still said to be the root.
#[test]
fn the_root_of_the_house_is_still_the_root() -> TestResult {
    let sandbox = house_in_user_home()?;
    let line = opening(&sandbox, &sandbox.user_home())?;
    assert!(
        line.starts_with("drawer home (from the root of the house) | "),
        "{line}"
    );
    Ok(())
}
