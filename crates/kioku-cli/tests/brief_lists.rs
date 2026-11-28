//! `kioku list` with the three filters that the orders of the brief use: what waits for the owner, the tasks with no
//! living part and the tasks that come from a memory that does not count any more.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{for_owner, hung, listed};
use harness::TestResult;
use tasks::{open, ready, said, take};

// the tasks of the owner that are alive, and not the ones that the owner took: they are told by their mark.
#[test]
fn for_owner_lists_the_tasks_with_the_mark_and_not_the_ones_the_owner_holds() -> TestResult {
    let (sandbox, _) = ready()?;
    let none = said(&sandbox, "ana", 0, &["list", "--for-owner"])?;
    assert!(none.stdout.contains("none"), "{none:?}");
    let wait = for_owner(&sandbox, "bo", "home", "Approve the roof budget")?;
    let other = for_owner(&sandbox, "bo", "app", "Sign the fence contract")?;
    let own = open(&sandbox, "pat", "Count the tiles")?;
    take(&sandbox, "pat", &own)?;
    let list = said(&sandbox, "ana", 0, &["list", "--for-owner"])?;
    assert_eq!(listed(&list), std::slice::from_ref(&wait), "{list:?}");
    let drawer = said(
        &sandbox,
        "ana",
        0,
        &["list", "--for-owner", "--drawer", "app"],
    )?;
    assert_eq!(listed(&drawer), std::slice::from_ref(&other), "{drawer:?}");
    let all = said(&sandbox, "ana", 0, &["list", "--for-owner", "--all"])?;
    let mut both = vec![wait, other];
    both.sort();
    assert_eq!(listed(&all), both, "{all:?}");
    Ok(())
}

// the filters go alone, with the drawer, the whole house or the limit; with a state, a holder or another filter they are
// a mistake of the command line, and the other filters keep showing what they showed.
#[test]
fn the_new_filters_go_alone() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, "ana", "Build the wall")?;
    let part = hung(&sandbox, "ana", "home", &mother, "Mix the mortar")?;
    for flags in [
        vec!["--for-owner", "--open"],
        vec!["--no-live-children", "--parked"],
        vec!["--stale-decision", "--by", "ana"],
        vec!["--for-owner", "--no-live-children"],
        vec!["--stale-decision", "--ideas"],
    ] {
        let mut args = vec!["list"];
        args.extend(flags.iter());
        let out = said(&sandbox, "ana", 2, &args)?;
        assert!(out.stderr.contains("--for-owner"), "{flags:?}: {out:?}");
    }
    let plain = said(&sandbox, "ana", 0, &["list"])?;
    assert_eq!(listed(&plain), {
        let mut v = vec![mother, part];
        v.sort();
        v
    });
    Ok(())
}
