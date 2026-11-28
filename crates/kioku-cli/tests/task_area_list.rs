//! Areas in the lists: the plain list leaves them out and ends with a line that names them; `list --areas` shows them
//! with their memories and what lives under them.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use tasks::{open, open_child, opened_id, ready, refused, said};

fn area(
    sandbox: &Sandbox,
    title: &str,
    name: &str,
    args: &[&str],
) -> Result<String, Box<dyn std::error::Error>> {
    let mut all = vec!["open", "--area", title, "--name", name, "--why", "x"];
    all.extend(args);
    Ok(opened_id(&said(sandbox, "ana", 0, &all)?))
}

fn last_line(stdout: &str) -> &str {
    stdout.lines().last().unwrap_or_default()
}

// the plain list never shows an area among the tasks; its last line names the alive areas by short name, with their
// memories; with a state, a holder, every drawer or another kind of list there is no such line.
#[test]
fn the_plain_list_leaves_the_areas_out_and_ends_with_a_line_that_names_them() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = said(&sandbox, "ana", 0, &["list"])?;
    assert!(!out.stdout.contains("areas ("), "{out:?}");
    let farm = area(&sandbox, "Keep the fields producing", "Farm", &[])?;
    let billing = area(&sandbox, "Every invoice gets paid", "Billing", &[])?;
    let out = said(&sandbox, "ana", 0, &["list"])?;
    assert!(
        out.stdout.lines().any(|line| line.starts_with("none")),
        "{out:?}"
    );
    assert_eq!(
        last_line(&out.stdout),
        format!("areas (2): Billing {billing} (0), Farm {farm} (0)")
    );
    assert_eq!(out.stdout.lines().count(), 3, "{out:?}");
    let late = open_child(&sandbox, "ana", &billing, "Collect october bills")?;
    let call = open_child(&sandbox, "ana", &late, "Call the bank")?;
    let plan = open(&sandbox, "ana", "Plan the harvest")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &billing,
            "--kind",
            "lesson",
            "How bills get paid",
            "By transfer",
        ],
    )?;
    let out = said(&sandbox, "ana", 0, &["list"])?;
    for id in [&late, &call, &plan] {
        assert!(out.stdout.contains(id.as_str()), "{id}: {out:?}");
    }
    assert!(!out.stdout.contains(&format!("{billing} |")), "{out:?}");
    assert_eq!(
        last_line(&out.stdout),
        format!("areas (2): Billing {billing} (1), Farm {farm} (0)")
    );
    for flag in [
        vec!["--open"],
        vec!["--active"],
        vec!["--parked"],
        vec!["--closed"],
        vec!["--by", "ana"],
        vec!["--all"],
        vec!["--today"],
        vec!["--ideas"],
        vec!["--ready"],
        vec!["--old-decision"],
    ] {
        let mut args = vec!["list"];
        args.extend(flag.iter());
        let out = said(&sandbox, "ana", 0, &args)?;
        assert!(
            !out.stdout.contains(&billing) && !out.stdout.contains("areas ("),
            "{flag:?}: {out:?}"
        );
    }
    Ok(())
}

// `list --areas` shows only the areas of the drawer with their state, title, short name, memories and what lives under
// them: held, ready and waiting; what is closed does not count; another drawer's areas and the ideas are left out.
#[test]
fn the_list_of_areas_counts_what_lives_under_each_one() -> TestResult {
    let (sandbox, _) = ready()?;
    let empty = said(&sandbox, "ana", 0, &["list", "--areas"])?;
    assert!(
        empty.stdout.starts_with("drawer home: alive areas"),
        "{empty:?}"
    );
    assert!(
        empty.stdout.lines().any(|line| line.starts_with("none")),
        "{empty:?}"
    );
    assert!(!empty.stdout.contains("task"), "{empty:?}");
    let billing = area(&sandbox, "Every invoice gets paid", "Billing", &[])?;
    let farm = area(&sandbox, "Keep the fields producing", "Farm", &[])?;
    let one = open_child(&sandbox, "ana", &billing, "Collect october bills")?;
    let held = open_child(&sandbox, "ana", &one, "Call the bank")?;
    let parked = open_child(&sandbox, "ana", &billing, "Renew the insurance")?;
    let gone = open_child(&sandbox, "ana", &billing, "Count the cash")?;
    said(&sandbox, "ana", 0, &["take", &held])?;
    said(&sandbox, "bo", 0, &["take", &parked])?;
    said(
        &sandbox,
        "bo",
        0,
        &["park", &parked, "--note", "Waiting for the broker"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &gone, "--abandoned", "--reason", "Counted"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &billing,
            "--kind",
            "lesson",
            "How bills get paid",
            "By transfer",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "Maybe sell honey", "--why", "Bees"],
    )?;
    area_in_app(&sandbox, &billing, &held)?;
    let out = said(&sandbox, "ana", 0, &["list", "--areas"])?;
    assert!(
        out.stdout.starts_with("drawer home: alive areas"),
        "{out:?}"
    );
    assert!(out.stdout.lines().any(|line| line == format!("{billing} | open | Every invoice gets paid | name Billing | memories 1 | 1 active | 1 ready | 2 waiting")), "{out:?}");
    assert!(out.stdout.lines().any(|line| line == format!("{farm} | open | Keep the fields producing | name Farm | memories 0 | 0 active | 0 ready | 0 waiting")), "{out:?}");
    assert!(
        !out.stdout.contains("Shed") && !out.stdout.contains("honey"),
        "{out:?}"
    );
    // a closed area leaves the alive ones and shows with --closed
    said(
        &sandbox,
        "ana",
        0,
        &["close", &farm, "--abandoned", "--reason", "Sold"],
    )?;
    let closed = said(&sandbox, "ana", 0, &["list", "--areas", "--closed"])?;
    assert!(
        closed.stdout.starts_with("drawer home: closed areas"),
        "{closed:?}"
    );
    assert!(
        closed.stdout.contains(&format!("{farm} | closed ")),
        "{closed:?}"
    );
    assert!(!closed.stdout.contains(&billing), "{closed:?}");
    let alive = said(&sandbox, "ana", 0, &["list", "--areas"])?;
    assert!(!alive.stdout.contains(&farm), "{alive:?}");
    assert_eq!(
        last_line(&said(&sandbox, "ana", 0, &["list"])?.stdout),
        format!("areas (1): Billing {billing} (1)")
    );
    // every drawer
    let every = said(&sandbox, "ana", 0, &["list", "--areas", "--all"])?;
    assert!(
        every.stdout.contains("Shed") && every.stdout.contains(&billing),
        "{every:?}"
    );
    Ok(())
}

fn area_in_app(sandbox: &Sandbox, billing: &str, held: &str) -> TestResult {
    said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Bills of the workshop",
            "--name",
            "Shed",
            "--why",
            "x",
            "--drawer",
            "app",
        ],
    )?;
    // a task of another drawer that was moved into the area lives somewhere else and does not count here
    let far = opened_id(&said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "A cheque is owed",
            "--drawer",
            "app",
            "Mail the cheque",
        ],
    )?);
    said(
        sandbox,
        "ana",
        0,
        &["move", &far, "--to", billing, "--reason", "It is billing"],
    )?;
    // what hangs from that task is in the other drawer too; and a task that waits for a live one is waiting
    said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "Stamps",
            "--parent",
            &far,
            "Count the stamps",
        ],
    )?;
    said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "Shutters",
            "--parent",
            billing,
            "--after",
            held,
            "Hang the shutters",
        ],
    )?;
    Ok(())
}

// what does not go with the list of areas is a usage error that names the option and writes nothing.
#[test]
fn the_list_of_areas_goes_with_no_other_kind_of_list() -> TestResult {
    let (sandbox, _) = ready()?;
    for other in [
        vec!["--open"],
        vec!["--ideas"],
        vec!["--today"],
        vec!["--ready"],
        vec!["--by", "ana"],
        vec!["--limit", "3"],
        vec!["--old-decision"],
    ] {
        let mut args = vec!["list", "--areas"];
        args.extend(other.iter());
        let out = refused(&sandbox, "ana", 2, &args)?;
        assert!(out.stderr.contains("--areas"), "{other:?}: {out:?}");
        assert!(
            out.stderr.contains("does not go with"),
            "{other:?}: {out:?}"
        );
    }
    refused(
        &sandbox,
        "ana",
        2,
        &["list", "--areas", "--all", "--drawer", "app"],
    )?;
    refused(&sandbox, "ana", 2, &["list", "--areas", "Loose"])?;
    Ok(())
}

// the areas come by short name, whatever the capitals and whatever their ids.
#[test]
fn the_areas_come_by_short_name() -> TestResult {
    let (sandbox, _) = ready()?;
    let mut made = Vec::new();
    for (title, name) in [
        ("Figs", "Fig"),
        ("Dates", "Date"),
        ("Cherries", "Cherry"),
        ("Bananas", "banana"),
        ("Apples", "Apple"),
        ("Eggs", "Eel"),
    ] {
        made.push((name, area(&sandbox, title, name, &[])?));
    }
    made.sort_by_key(|(name, _)| name.to_lowercase());
    let each: Vec<String> = made
        .iter()
        .map(|(name, id)| format!("{name} {id} (0)"))
        .collect();
    let out = said(&sandbox, "ana", 0, &["list"])?;
    assert_eq!(
        last_line(&out.stdout),
        format!("areas (6): {}", each.join(", "))
    );
    Ok(())
}
