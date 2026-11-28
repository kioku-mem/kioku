//! `kioku brief`: the drawer by areas. Each area with the three counts of what lives under it, what has no area, what
//! hangs from the area of another drawer, the loose work before the work that hangs from an area, and no area as a task.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{area, brief, brief_in, for_owner, hung, ids, section};
use harness::TestResult;
use tasks::{open, opened_id, ready, said, take};

/// Opens a loose task of `drawer` as `agent` and returns its id.
fn loose(
    sandbox: &harness::Sandbox,
    drawer: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            drawer,
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

// each area comes by name with its id and three counts (in progress, ready, waiting, with what is parked among what
// waits), three at most with the order that lists the rest; what has no area is one line with the names; the area is
// no open task, and the loose work comes before the work that hangs from an area; `kioku list --areas` says the same.
#[test]
fn the_drawer_comes_by_areas_with_their_counts() -> TestResult {
    let (sandbox, app) = ready()?;
    let (l1, l2) = (
        loose(&sandbox, "app", "Paint the gate")?,
        loose(&sandbox, "app", "Fix the roof")?,
    );
    let billing = area(&sandbox, "app", "Billing work", "Billing")?;
    let garden = area(&sandbox, "app", "Garden work", "Garden")?;
    let roof = area(&sandbox, "app", "Roof work", "Roof")?;
    let shed = area(&sandbox, "app", "Shed work", "Shed")?;
    let h1 = hung(&sandbox, "ana", "app", &billing, "Send the invoices")?;
    let h2 = hung(&sandbox, "ana", "app", &billing, "Chase the debtor")?;
    take(&sandbox, "ana", &h2)?;
    hung(&sandbox, "ana", "app", &h1, "Print the labels")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--parent",
            &billing,
            "--after",
            &h1,
            "--why",
            "Because it is needed",
            "--",
            "Frame the pictures",
        ],
    )?;
    let h3 = hung(&sandbox, "bo", "app", &garden, "Plant the roses")?;
    take(&sandbox, "bo", &h3)?;
    said(
        &sandbox,
        "bo",
        0,
        &["park", &h3, "--note", "Waiting for seeds"],
    )?;
    for (parent, title) in [(&garden, "Water the lawn"), (&shed, "Stack the firewood")] {
        let id = hung(&sandbox, "ana", "app", parent, title)?;
        said(
            &sandbox,
            "ana",
            0,
            &["close", &id, "--abandoned", "--reason", "Gone"],
        )?;
    }
    let out = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(
        section(&out, "areas:"),
        [
            format!("  Billing | {billing} | 1 active | 2 ready | 1 waiting"),
            format!("  Garden | {garden} | 0 active | 0 ready | 1 waiting"),
            format!("  Roof | {roof} | 0 active | 0 ready | 0 waiting"),
            "  and 1 more | kioku list --areas".to_owned(),
            "  without an area: 2 alive | areas: Billing, Garden, Roof".to_owned(),
        ],
        "{out:?}"
    );
    for title in ["Billing work", "Garden work", "Roof work", "Shed work"] {
        assert!(!out.stdout.contains(title), "{title}: {out:?}");
    }
    assert_eq!(ids(&out, "open:"), [l2, l1], "{out:?}");
    assert_eq!(
        section(&out, "open:")[2],
        "  and 3 more | kioku list --open"
    );
    let at = |text: &str| out.stdout.find(text).unwrap_or(usize::MAX);
    assert!(
        at("open:") < at("areas:") && at("areas:") < at("kioku search"),
        "{out:?}"
    );
    // the list of the areas carries the same three counts on the line of each area
    let list = said(&sandbox, "ana", 0, &["list", "--drawer", "app", "--areas"])?;
    for line in section(&out, "areas:")
        .iter()
        .filter(|line| line.contains(" active | "))
    {
        let counts = line.split(" | ").skip(2).collect::<Vec<_>>().join(" | ");
        let id = line.split(" | ").nth(1).unwrap_or_default();
        assert!(
            list.stdout
                .lines()
                .any(|row| row.starts_with(id) && row.ends_with(&counts)),
            "{line}: {list:?}"
        );
    }
    Ok(())
}

// a drawer with no area has no section and no line of what is loose.
#[test]
fn a_drawer_without_areas_has_no_section() -> TestResult {
    let (sandbox, _) = ready()?;
    let dos = sandbox.add_drawer("dos", "projects/dos")?;
    open(&sandbox, "ana", "Paint the gate")?;
    let out = brief_in(&sandbox, "ana", &dos, &[])?;
    assert!(!out.stdout.contains("areas:"), "{out:?}");
    assert!(!out.stdout.contains("without an area"), "{out:?}");
    // the whole house has no areas either
    let (sandbox, _) = ready()?;
    area(&sandbox, "app", "Billing work", "Billing")?;
    let all = brief(&sandbox, "ana", &["--all"])?;
    assert!(!all.stdout.contains("areas:"), "{all:?}");
    Ok(())
}

// a task of another drawer that hangs from an area does not count in the area, comes out in the drawer where it lives
// and not as a loose one, and the list of the areas keeps the same counts.
#[test]
fn what_lives_in_another_drawer_is_not_counted_in_the_area() -> TestResult {
    let (sandbox, app) = ready()?;
    let dos = sandbox.add_drawer("dos", "projects/dos")?;
    let billing = area(&sandbox, "app", "Billing work", "Billing")?;
    let dos_area = area(&sandbox, "dos", "Dos work", "Dos")?;
    hung(&sandbox, "ana", "app", &billing, "Send the invoices")?;
    let moved = hung(&sandbox, "ana", "app", &billing, "Chase the debtor")?;
    let sweep = loose(&sandbox, "dos", "Sweep the yard")?;
    let relocated = sandbox
        .kioku(&["admin", "relocate", &moved, "--to", "dos", "--yes"])
        .run()?;
    assert_eq!(relocated.code, 0, "{relocated:?}");
    let here = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(
        section(&here, "areas:"),
        [format!(
            "  Billing | {billing} | 0 active | 1 ready | 0 waiting"
        )],
        "{here:?}"
    );
    assert!(!here.stdout.contains("Chase the debtor"), "{here:?}");
    assert!(!here.stdout.contains("without an area"), "{here:?}");
    let list = said(&sandbox, "ana", 0, &["list", "--drawer", "app", "--areas"])?;
    assert!(
        list.stdout.contains("0 active | 1 ready | 0 waiting"),
        "{list:?}"
    );
    let there = brief_in(&sandbox, "ana", &dos, &[])?;
    assert_eq!(ids(&there, "open:"), [sweep, moved], "{there:?}");
    assert_eq!(
        section(&there, "areas:"),
        [
            format!("  Dos | {dos_area} | 0 active | 0 ready | 0 waiting"),
            "  without an area: 1 alive | areas: Dos".to_owned(),
            "  of another drawer's area: 1 alive | app Billing".to_owned(),
        ],
        "{there:?}"
    );
    assert!(!there.stdout.contains("Billing work"), "{there:?}");
    Ok(())
}

// a task of the owner that hangs from no area is not a loose task of the drawer: the line of what has no area counts
// only the work of the agents, and the task of the owner stays in its own section.
#[test]
fn a_task_of_the_owner_is_not_counted_as_loose() -> TestResult {
    let (sandbox, app) = ready()?;
    area(&sandbox, "app", "Billing work", "Billing")?;
    loose(&sandbox, "app", "Paint the gate")?;
    let owned = for_owner(&sandbox, "ana", "app", "Approve the roof budget")?;
    let out = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(
        section(&out, "areas:")
            .into_iter()
            .filter(|line| line.contains("without an area"))
            .collect::<Vec<_>>(),
        ["  without an area: 1 alive | areas: Billing"],
        "{out:?}"
    );
    assert_eq!(ids(&out, "waiting for pat:"), [owned], "{out:?}");
    Ok(())
}
