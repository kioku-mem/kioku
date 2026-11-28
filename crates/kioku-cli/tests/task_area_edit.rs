//! Making an area of a task by editing it: what is said, what is written, what the history keeps, and what is refused.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{open, open_child, ready, refused, run, said, state, take, text};

fn fields(sandbox: &harness::Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!(
            "SELECT area || '|' || coalesce(parent, '-') || '|' || state || '|' || coalesce(holder, '-') || '|' || coalesce(name, '-') FROM task WHERE id = '{id}'"
        ),
    )
}

// a child becomes an area: it rises to the first level with what hangs from it, the answer says it was a child, and
// the history of the task and of its old parent says so.
#[test]
fn a_child_becomes_an_area_and_rises_with_what_hangs_from_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Order the workshop")?;
    let billing = open_child(&sandbox, "ana", &work, "Billing work")?;
    let late = open_child(&sandbox, "ana", &billing, "Collect october bills")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &billing,
            "--area",
            "--name",
            "Billing",
            "--reason",
            "It is a department, not a step",
        ],
    )?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some(format!("edited {billing} | name, area").as_str())
    );
    for wanted in [
        "area was: no".to_owned(),
        "area now: yes".to_owned(),
        format!("was a child of {work}"),
        format!("see the whole history with: kioku history {billing}"),
    ] {
        assert!(lines.contains(&wanted.as_str()), "{wanted}: {out:?}");
    }
    assert_eq!(fields(&sandbox, &billing)?, "1|-|open|-|Billing");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{late}'")
        )?,
        billing
    );
    let history = said(&sandbox, "bo", 0, &["history", &billing])?;
    let line = history
        .stdout
        .lines()
        .find(|line| line.contains("| ana | edited"))
        .unwrap_or_default();
    for piece in [
        "area: no -> yes",
        &format!("parent: {work} -> none"),
        "It is a department, not a step",
    ] {
        assert!(line.contains(piece), "{piece}: {history:?}");
    }
    let old = said(&sandbox, "bo", 0, &["history", &work])?;
    let gone = old
        .stdout
        .lines()
        .find(|line| line.contains("child_out"))
        .unwrap_or_default();
    assert!(gone.contains(&format!("{billing} to none")), "{old:?}");
    assert!(gone.contains("It is a department, not a step"), "{old:?}");
    assert!(
        !said(&sandbox, "bo", 0, &["show", &work])?
            .stdout
            .contains(&billing)
    );
    // twice: it is said
    let again = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &billing, "--area", "--reason", "Again"],
    )?;
    assert!(again.stderr.contains("already an area"), "{again:?}");
    Ok(())
}

// a task of the first level with its name becomes an area alone; the one that is taken by the caller comes back open
// and without a holder, and the one that is parked loses the note it was parked with.
#[test]
fn a_first_level_task_becomes_an_area_and_nobody_holds_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let farm = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "The fields give less",
            "--name",
            "Farm",
            "Keep the fields producing",
        ],
    )?;
    let farm = tasks::opened_id(&farm);
    let out = said(
        &sandbox,
        "ana",
        0,
        &["edit", &farm, "--area", "--reason", "A department"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {farm} | area").as_str())
    );
    assert!(!out.stdout.contains("was a child of"), "{out:?}");
    assert_eq!(fields(&sandbox, &farm)?, "1|-|open|-|Farm");
    // one that the caller holds
    let gate = open(&sandbox, "ana", "Repair the gate")?;
    take(&sandbox, "ana", &gate)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &gate,
            "--area",
            "--name",
            "Gate",
            "--reason",
            "A department",
        ],
    )?;
    assert_eq!(state(&sandbox, &gate)?, "open -");
    let history = said(&sandbox, "bo", 0, &["history", &gate])?;
    assert!(!history.stdout.contains("reopened"), "{history:?}");
    // one that was parked and taken again shows its old note, and no more after the edit
    let door = open(&sandbox, "ana", "Hang the door")?;
    take(&sandbox, "ana", &door)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &door, "--note", "Waiting for hinges"],
    )?;
    take(&sandbox, "ana", &door)?;
    assert!(
        said(&sandbox, "ana", 0, &["show", &door])?
            .stdout
            .contains("Waiting for hinges")
    );
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &door,
            "--area",
            "--name",
            "Doors",
            "--reason",
            "A department",
        ],
    )?;
    assert_eq!(state(&sandbox, &door)?, "open -");
    assert!(
        !said(&sandbox, "ana", 0, &["show", &door])?
            .stdout
            .contains("Waiting for hinges")
    );
    // one that another agent holds is not made an area
    let shed = open(&sandbox, "bo", "Paint the shed")?;
    take(&sandbox, "bo", &shed)?;
    let held = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit", &shed, "--area", "--name", "Shed", "--reason", "Not mine",
        ],
    )?;
    assert!(held.stderr.contains("held by bo"), "{held:?}");
    assert_eq!(state(&sandbox, &shed)?, "active bo");
    Ok(())
}

// without a short name, with the name of another live area, or with what makes a task something else, nothing becomes
// an area, and the message says why.
#[test]
fn what_cannot_be_an_area_is_refused_with_its_cause() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Keep the fields",
            "--name",
            "Farm",
            "--why",
            "x",
        ],
    )?;
    let first = tasks::opened_id(&first);
    let attic = open(&sandbox, "ana", "Sweep the attic")?;
    let no_name = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &attic, "--area", "--reason", "A department"],
    )?;
    assert!(no_name.stderr.contains("--name"), "{no_name:?}");
    for other in [
        vec!["--no-name"],
        vec!["--for", "bo"],
        vec!["--after", first.as_str()],
        vec!["--drop-after", first.as_str()],
        vec!["--done-when", "It is swept"],
    ] {
        let mut args = vec!["edit", attic.as_str(), "--area", "--reason", "A department"];
        args.extend(other.iter());
        let out = refused(&sandbox, "ana", 2, &args)?;
        assert!(
            out.stderr
                .contains(other.first().copied().unwrap_or_default()),
            "{out:?}"
        );
    }
    let taken = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &attic,
            "--area",
            "--name",
            "farm",
            "--reason",
            "Same name",
        ],
    )?;
    assert!(taken.stderr.contains(&first), "{taken:?}");
    assert!(taken.stderr.contains("already"), "{taken:?}");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &attic,
            "--area",
            "--name",
            "Attic",
            "--reason",
            "A department",
        ],
    )?;
    Ok(())
}

// an idea, the parent of the ideas and a debt are not made areas, and a worker leaves a jot instead.
#[test]
fn an_idea_a_debt_and_a_worker_do_not_make_an_area() -> TestResult {
    let (sandbox, _) = ready()?;
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "Maybe sell honey", "--why", "Bees"],
    )?;
    let idea = text(&sandbox, "SELECT id FROM task WHERE idea = 1")?;
    let mother = text(&sandbox, "SELECT id FROM task WHERE idea = 2")?;
    for id in [&idea, &mother] {
        let out = refused(
            &sandbox,
            "ana",
            1,
            &[
                "edit",
                id,
                "--area",
                "--name",
                "Honey",
                "--reason",
                "A department",
            ],
        )?;
        assert!(out.stderr.contains("idea"), "{out:?}");
    }
    let work = open(&sandbox, "ana", "Order the workshop")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "The carpenter is owed",
            "--parent",
            &work,
            "--debt",
            "Pay the carpenter",
        ],
    )?;
    let debt = text(&sandbox, "SELECT id FROM task WHERE debt = 1")?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &debt,
            "--area",
            "--name",
            "Owed",
            "--reason",
            "A department",
        ],
    )?;
    assert!(out.stderr.contains("debt"), "{out:?}");
    // a worker leaves a jot instead
    assert_eq!(
        run(
            &sandbox,
            "wil",
            &["edit", &work, "--area", "--name", "W", "--reason", "x"]
        )?
        .code,
        1
    );
    Ok(())
}

// the title and the name of an area change with their reason, and neither may be the one of another live area; an
// area keeps its name and its place, and has no done-when.
#[test]
fn an_area_is_renamed_with_its_reason_and_keeps_what_it_needs() -> TestResult {
    let (sandbox, _) = ready()?;
    let one = tasks::opened_id(&said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Every invoice gets paid",
            "--name",
            "Billing",
            "--why",
            "x",
        ],
    )?);
    let two = tasks::opened_id(&said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Keep the fields",
            "--name",
            "Farm",
            "--why",
            "x",
        ],
    )?);
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &one,
            "--title",
            "Invoices are paid",
            "--name",
            "Invoices",
            "--reason",
            "Reads better",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {one} | title, name").as_str())
    );
    assert_eq!(fields(&sandbox, &one)?, "1|-|open|-|Invoices");
    let title = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &two,
            "--title",
            "invoices  ARE paid",
            "--reason",
            "Same title",
        ],
    )?;
    assert!(title.stderr.contains("already alive"), "{title:?}");
    assert!(title.stderr.contains(&one), "{title:?}");
    let name = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &two, "--name", "invoices", "--reason", "Same name"],
    )?;
    assert!(
        name.stderr.contains(&one) && name.stderr.contains("already"),
        "{name:?}"
    );
    Ok(())
}

// an area keeps its short name, carries no done-when, and the mark has no way back.
#[test]
fn an_area_keeps_its_name_and_has_no_done_when() -> TestResult {
    let (sandbox, _) = ready()?;
    let two = tasks::opened_id(&said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Keep the fields",
            "--name",
            "Farm",
            "--why",
            "x",
        ],
    )?);
    let no_name = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &two, "--no-name", "--reason", "Nameless"],
    )?;
    assert!(no_name.stderr.contains("area"), "{no_name:?}");
    let rod = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &two,
            "--done-when",
            "All is paid",
            "--reason",
            "A way to know",
        ],
    )?;
    assert!(rod.stderr.contains("area"), "{rod:?}");
    let back = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &two, "--no-area", "--reason", "No more"],
    )?;
    assert!(back.stderr.contains("--no-area"), "{back:?}");
    Ok(())
}
