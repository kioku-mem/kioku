//! `kioku list`: what is alive in the drawer in the order of the work, with its filters and its limit.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use tasks::{open, ready, run, said, take};

fn ids(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| {
            line.split(" | ")
                .nth(1)
                .is_some_and(|state| ["open", "active", "parked", "closed"].contains(&state))
        })
        .filter_map(|line| line.split(' ').next().map(str::to_owned))
        .collect()
}

fn world() -> Result<(Sandbox, std::path::PathBuf, [String; 6]), Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    let opal = open(&sandbox, "ana", "Opal lantern")?;
    let amber = open(&sandbox, "ana", "Amber kettle")?;
    let pearl = open(&sandbox, "ana", "Pearl anchor")?;
    let coral = open(&sandbox, "ana", "Coral basket")?;
    let bronze = open(&sandbox, "bo", "Bronze ladder")?;
    let made = sandbox
        .kioku(&["open", "--why", "x", "Xenon beacon"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let xenon = made.stdout.split(' ').nth(1).unwrap_or_default().to_owned();
    take(&sandbox, "ana", &pearl)?;
    let long = "long note ".repeat(60);
    said(&sandbox, "ana", 0, &["park", &pearl, "--note", &long])?;
    take(&sandbox, "ana", &amber)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &coral,
            "--abandoned",
            "--reason",
            "Dropped for now",
        ],
    )?;
    take(&sandbox, "bo", &bronze)?;
    Ok((sandbox, app, [opal, amber, pearl, coral, bronze, xenon]))
}

// what is alive in the drawer comes in the order active, parked, open; the first line says how to see the rest and
// does not offer the filter in use; a line is at most 300 letters and a longer one ends in dots.
#[test]
fn list_shows_what_is_alive_in_its_order() -> TestResult {
    let (sandbox, _, [opal, amber, pearl, _coral, bronze, _]) = world()?;
    let out = said(&sandbox, "ana", 0, &["list"])?;
    let shown = ids(&out);
    let at = |id: &String| shown.iter().position(|found| found == id);
    assert_eq!(shown.len(), 4, "{out:?}");
    assert!(
        at(&amber) < at(&pearl) && at(&bronze) < at(&pearl) && at(&pearl) < at(&opal),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .next()
            .is_some_and(|first| first.contains("--closed")),
        "{out:?}"
    );
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with(&pearl))
        .unwrap_or_default();
    assert!(
        line.chars().count() <= 300 && line.ends_with("..."),
        "{line}"
    );
    assert!(
        line.contains(" | parked | ") && line.contains("long note"),
        "{line}"
    );
    let closed = said(&sandbox, "ana", 0, &["list", "--closed"])?;
    assert!(
        !closed
            .stdout
            .lines()
            .next()
            .unwrap_or_default()
            .contains("--closed"),
        "{closed:?}"
    );
    Ok(())
}

// the filters pick the state, the holder and the drawer; the closed ones say their result and their reason; every
// drawer says which one each line is in.
#[test]
fn list_filters_by_state_holder_and_drawer() -> TestResult {
    let (sandbox, _, [opal, amber, pearl, coral, bronze, xenon]) = world()?;
    assert_eq!(ids(&said(&sandbox, "ana", 0, &["list", "--open"])?), [opal]);
    let mut active = ids(&said(&sandbox, "ana", 0, &["list", "--active"])?);
    active.sort();
    let mut want = vec![amber, bronze.clone()];
    want.sort();
    assert_eq!(active, want);
    assert_eq!(
        ids(&said(&sandbox, "ana", 0, &["list", "--parked"])?),
        [pearl]
    );
    let closed = said(&sandbox, "ana", 0, &["list", "--closed"])?;
    assert_eq!(ids(&closed), std::slice::from_ref(&coral));
    let line = closed
        .stdout
        .lines()
        .find(|line| line.starts_with(&coral))
        .unwrap_or_default();
    assert!(
        line.contains("abandoned") && line.contains("Dropped for now"),
        "{line}"
    );
    assert_eq!(
        ids(&said(&sandbox, "ana", 0, &["list", "--by", "bo"])?),
        [bronze]
    );
    assert_eq!(
        ids(&said(&sandbox, "ana", 0, &["list", "--drawer", "app"])?),
        std::slice::from_ref(&xenon)
    );
    let all = said(&sandbox, "ana", 0, &["list", "--all"])?;
    assert_eq!(ids(&all).len(), 5, "{all:?}");
    let line = all
        .stdout
        .lines()
        .find(|line| line.starts_with(&xenon))
        .unwrap_or_default();
    assert!(line.contains("drawer app"), "{line}");
    Ok(())
}

// the limit says how many more there are and names the option; an empty list says none and points to every
// drawer; two state filters are a usage error; an agent that does not exist is refused with the ones there are.
#[test]
fn list_has_its_limit_its_none_and_its_refusals() -> TestResult {
    let (sandbox, _, _) = world()?;
    let out = said(&sandbox, "ana", 0, &["list", "--limit", "2"])?;
    assert_eq!(ids(&out).len(), 2, "{out:?}");
    assert!(
        out.stdout.contains("more") && out.stdout.contains("--limit"),
        "{out:?}"
    );
    let none = said(&sandbox, "ana", 0, &["list", "--by", "bo", "--open"])?;
    assert!(
        none.stdout.contains("none") && none.stdout.contains("--all"),
        "{none:?}"
    );
    assert!(ids(&none).is_empty());
    said(&sandbox, "ana", 2, &["list", "--open", "--closed"])?;
    said(&sandbox, "ana", 2, &["list", "--all", "--drawer", "app"])?;
    let unknown = said(&sandbox, "ana", 1, &["list", "--by", "nobody"])?;
    assert!(
        unknown.stderr.contains("nobody") && unknown.stderr.contains("ana"),
        "{unknown:?}"
    );
    let outside = sandbox
        .kioku(&["list"])
        .agent("ana")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    assert!(outside.stderr.contains("--drawer"), "{outside:?}");
    Ok(())
}

// a worker reads the list; the personal drawer is not in the list of every drawer; a note by another agent is
// signed in its line.
#[test]
fn list_reads_for_a_worker_and_leaves_the_personal_drawer_out() -> TestResult {
    let (sandbox, _, [_, amber, ..]) = world()?;
    said(
        &sandbox,
        "pat",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "x",
            "Private chore",
        ],
    )?;
    said(
        &sandbox,
        "bo",
        0,
        &["note", &amber, "A hint from another agent"],
    )?;
    let out = said(&sandbox, "wil", 0, &["list", "--all", "--limit", "20"])?;
    assert!(!out.stdout.contains("Private chore"), "{out:?}");
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with(&amber))
        .unwrap_or_default();
    assert!(
        line.contains("note by bo: A hint from another agent"),
        "{line}"
    );
    let own = run(&sandbox, "pat", &["list", "--drawer", "personal"])?;
    assert!(own.stdout.contains("Private chore"), "{own:?}");
    Ok(())
}

// without --limit a list shows up to thirty tasks, so the live tasks of a drawer are seen; --limit still cuts and
// says how many more there are.
#[test]
fn list_shows_thirty_by_default() -> TestResult {
    let (sandbox, _) = ready()?;
    let words = [
        "amber", "birch", "cedar", "dune", "ember", "falcon", "garnet", "heron", "iris", "jasper",
        "kelp", "lotus", "maple", "nectar", "onyx", "pebble", "quartz", "raven", "sorrel",
        "thistle", "umber", "violet", "willow", "xylem", "yarrow", "zinc", "acorn", "basil",
        "clover", "daisy", "elder",
    ];
    for word in words {
        open(&sandbox, "ana", &format!("{word} work"))?;
    }
    let out = said(&sandbox, "ana", 0, &["list"])?;
    assert_eq!(ids(&out).len(), 30, "{out:?}");
    assert!(
        out.stdout.contains("1 more") && out.stdout.contains("--limit"),
        "{out:?}"
    );
    let few = said(&sandbox, "ana", 0, &["list", "--limit", "2"])?;
    assert_eq!(ids(&few).len(), 2, "{few:?}");
    assert!(few.stdout.contains("29 more"), "{few:?}");
    Ok(())
}
