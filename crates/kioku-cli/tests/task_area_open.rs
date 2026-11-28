//! Opening an area: what the answer says, what is written, what the history keeps and what is refused with its cause.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{open, open_child, opened_id, ready, refused, run, said, text};

const OPEN: [&str; 7] = [
    "open",
    "--area",
    "Every invoice gets paid",
    "--name",
    "Billing",
    "--why",
    "Bills are a topic of their own",
];

// an area is born open, at the first level, held by nobody, in the name of the one who opens it; the answer says it is
// an area and how to put tasks in it, and its history says so too.
#[test]
fn an_area_is_born_open_at_the_first_level_and_held_by_nobody() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = said(&sandbox, "ana", 0, &OPEN)?;
    let id = opened_id(&out);
    let mut lines = out.stdout.lines();
    assert_eq!(
        lines.next(),
        Some(format!("opened {id} | drawer home | open | area").as_str())
    );
    assert_eq!(
        lines.next(),
        Some(format!("move tasks into it: kioku move <task> --to {id}").as_str())
    );
    assert_eq!(lines.next(), None);
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT area || '|' || coalesce(parent, '-') || '|' || coalesce(holder, '-') || '|' || state || '|' || name || '|' || created_by || '|' || coalesce(description, '-') FROM task WHERE id = '{id}'"
            )
        )?,
        "1|-|-|open|Billing|ana|-"
    );
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    assert!(
        history
            .stdout
            .lines()
            .any(|line| line.ends_with("| ana | opened | area")),
        "{history:?}"
    );
    // a description is kept, and the answer does not change
    let described = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Keep the fields producing",
            "--name",
            "Farm",
            "--why",
            "The fields are a topic",
            "--description",
            "docs/farm.md",
        ],
    )?;
    let farm = opened_id(&described);
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT description FROM task WHERE id = '{farm}'")
        )?,
        "docs/farm.md"
    );
    // tasks hang from it like from any task
    let child = open_child(&sandbox, "ana", &id, "Collect the october bills")?;
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent || '|' || area FROM task WHERE id = '{child}'")
        )?,
        format!("{id}|0")
    );
    Ok(())
}

// without its short name or its reason, or with a name that is blank or too long, no area is born; the message says
// which option is missing.
#[test]
fn an_area_needs_its_name_and_its_reason() -> TestResult {
    let (sandbox, _) = ready()?;
    let no_name = refused(
        &sandbox,
        "ana",
        2,
        &["open", "--area", "Pay the rent", "--why", "Rent is due"],
    )?;
    assert!(no_name.stderr.contains("--name"), "{no_name:?}");
    refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--area",
            "Pay the rent",
            "--name",
            "   ",
            "--why",
            "Rent is due",
        ],
    )?;
    let long = "n".repeat(33);
    let too_long = refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--area",
            "Pay the rent",
            "--name",
            &long,
            "--why",
            "Rent is due",
        ],
    )?;
    assert!(too_long.stderr.contains("32"), "{too_long:?}");
    let no_why = refused(
        &sandbox,
        "ana",
        2,
        &["open", "--area", "Pay the rent", "--name", "Rent"],
    )?;
    assert!(no_why.stderr.contains("--why"), "{no_why:?}");
    refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--area",
            "  ",
            "--name",
            "Rent",
            "--why",
            "Rent is due",
        ],
    )?;
    let twice = refused(
        &sandbox,
        "ana",
        2,
        &[
            "open", "--area", "One", "--area", "Two", "--name", "Rent", "--why", "x",
        ],
    )?;
    assert!(twice.stderr.contains("--area"), "{twice:?}");
    assert_eq!(
        text(&sandbox, "SELECT CAST(count(*) AS TEXT) FROM task")?,
        "0"
    );
    Ok(())
}

// the short name of an area is its own in its drawer, whatever the capitals, and the title is the one of no live task;
// another drawer may use the name, and a closed area leaves it free.
#[test]
fn two_areas_of_a_drawer_do_not_share_a_name_or_a_title() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = opened_id(&said(&sandbox, "ana", 0, &OPEN)?);
    for name in ["Billing", "billing", "BILLING"] {
        let out = refused(
            &sandbox,
            "ana",
            1,
            &[
                "open",
                "--area",
                "Another way to bill",
                "--name",
                name,
                "--why",
                "x",
            ],
        )?;
        assert!(out.stderr.contains("already"), "{out:?}");
        assert!(out.stderr.contains(&first), "{out:?}");
    }
    let same_title = refused(
        &sandbox,
        "ana",
        1,
        &[
            "open",
            "--area",
            "every invoice  gets paid",
            "--name",
            "Other",
            "--why",
            "x",
        ],
    )?;
    assert!(
        same_title.stderr.contains("already alive"),
        "{same_title:?}"
    );
    assert!(same_title.stderr.contains(&first), "{same_title:?}");
    // a task of the same words stops the area in the same way
    let task = open(&sandbox, "ana", "Collect the october bills")?;
    let twin = refused(
        &sandbox,
        "ana",
        1,
        &[
            "open",
            "--area",
            "Collect the october bills",
            "--name",
            "Oct",
            "--why",
            "x",
        ],
    )?;
    assert!(twin.stderr.contains("already alive"), "{twin:?}");
    assert!(twin.stderr.contains(&task), "{twin:?}");
    // the same name in another drawer is fine
    let other = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Bills of the shop",
            "--name",
            "Billing",
            "--why",
            "x",
            "--drawer",
            "app",
        ],
    )?;
    assert!(other.stdout.contains("drawer app"), "{other:?}");
    // a closed area leaves its name free
    said(
        &sandbox,
        "ana",
        0,
        &["close", &first, "--abandoned", "--reason", "No more bills"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "open", "--area", "Invoices", "--name", "Billing", "--why", "x",
        ],
    )?;
    Ok(())
}

// an area goes with no other option that makes a task something else: the answer is a usage error that says `area` and
// names the option, and nothing is born.
#[test]
fn an_area_is_not_opened_with_what_makes_a_task_something_else() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, "ana", "Order the workshop")?;
    let others = [
        ("--parent", mother.as_str()),
        ("--for", "bo"),
        ("--idea", "A loose idea"),
        ("--after", mother.as_str()),
        ("--done-when", "The rent is paid"),
        ("--decision", "1"),
    ];
    for (option, value) in others {
        let out = refused(
            &sandbox,
            "ana",
            2,
            &[
                "open",
                "--area",
                "Pay the rent",
                "--name",
                "Rent",
                "--why",
                "x",
                option,
                value,
            ],
        )?;
        assert!(out.stderr.contains("area"), "{option}: {out:?}");
        assert!(out.stderr.contains(option), "{option}: {out:?}");
        assert!(out.stderr.contains("does not go with"), "{option}: {out:?}");
    }
    let debt = refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--area",
            "Pay the rent",
            "--name",
            "Rent",
            "--why",
            "x",
            "--debt",
        ],
    )?;
    assert!(debt.stderr.contains("area"), "{debt:?}");
    assert!(debt.stderr.contains("--debt"), "{debt:?}");
    let loose = refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--area",
            "Pay the rent",
            "--name",
            "Rent",
            "--why",
            "x",
            "A loose title",
        ],
    )?;
    assert!(loose.stderr.contains("area"), "{loose:?}");
    // a worker leaves a jot instead
    let worker = run(&sandbox, "wil", &OPEN)?;
    assert_eq!(worker.code, 1, "{worker:?}");
    assert_eq!(
        text(
            &sandbox,
            "SELECT CAST(count(*) AS TEXT) FROM task WHERE area = 1"
        )?,
        "0"
    );
    Ok(())
}

// an area stops at the door of the tasks that are alike, as any task does, and `--new` opens it anyway.
#[test]
fn an_area_stops_at_the_door_of_alike_tasks() -> TestResult {
    let (sandbox, _) = ready()?;
    let printer = open(&sandbox, "ana", "Fix the printer")?;
    let args = [
        "open",
        "--area",
        "Fix the old printer",
        "--name",
        "Print",
        "--why",
        "x",
    ];
    let out = refused(&sandbox, "ana", 1, &args)?;
    assert!(out.stderr.contains(&printer), "{out:?}");
    assert!(out.stderr.contains("--new"), "{out:?}");
    let mut with_new = args.to_vec();
    with_new.push("--new");
    said(&sandbox, "ana", 0, &with_new)?;
    Ok(())
}
