//! The short name and the description of a task, from the terminal: they are given when a task is opened, shown
//! when it is shown and the name is shown when tasks are listed.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, opened_id, ready, run, said, text};

// a task opened with a short name keeps it next to the long title, which is not touched; a task opened without one
// has none, and neither has a description unless it is given.
#[test]
fn a_task_opens_with_a_short_name_and_a_description() -> TestResult {
    let (sandbox, _) = ready()?;
    let named = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "The gate sags",
            "--name",
            "Gate",
            "--description",
            "docs/gate.md",
            "--",
            "Mend the garden gate",
        ],
    )?;
    let plain = said(
        &sandbox,
        "ana",
        0,
        &["open", "--why", "The shed peels", "--", "Paint the shed"],
    )?;
    let (named, plain) = (opened_id(&named), opened_id(&plain));
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT title || '|' || name || '|' || description FROM task WHERE id = '{named}'"
            )
        )?,
        "Mend the garden gate|Gate|docs/gate.md"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT name FROM task WHERE id = '{plain}'")
        )?,
        "-"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT description FROM task WHERE id = '{plain}'")
        )?,
        "-"
    );
    Ok(())
}

// showing a task tells its name and its description in a line each, and a task without them has no such line.
#[test]
fn show_tells_the_name_and_the_description_only_when_there_are() -> TestResult {
    let (sandbox, _) = ready()?;
    let named = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "The gate sags",
            "--name",
            "Gate",
            "--description",
            "docs/gate.md",
            "Mend the garden gate",
        ],
    )?;
    let named = opened_id(&named);
    let plain = tasks::open(&sandbox, "ana", "Paint the shed")?;
    let shown = said(&sandbox, "bo", 0, &["show", &named])?;
    assert!(shown.stdout.contains("\nname: Gate\n"), "{shown:?}");
    assert!(
        shown.stdout.contains("\ndescription: docs/gate.md\n"),
        "{shown:?}"
    );
    let shown = said(&sandbox, "bo", 0, &["show", &plain])?;
    assert!(!shown.stdout.contains("name:"), "{shown:?}");
    assert!(!shown.stdout.contains("description:"), "{shown:?}");
    Ok(())
}

// listing tells the name after the title, before the rest of the line; a task without a name has the line it always
// had.
#[test]
fn list_shows_the_name_after_the_title_and_a_task_without_one_is_unchanged() -> TestResult {
    let (sandbox, _) = ready()?;
    let named = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "The gate sags",
            "--name",
            "Gate",
            "Mend the garden gate",
        ],
    )?;
    let named = opened_id(&named);
    let plain = tasks::open(&sandbox, "ana", "Paint the shed")?;
    said(&sandbox, "ana", 0, &["take", &named])?;
    let listed = said(&sandbox, "bo", 0, &["list"])?;
    let lines: Vec<&str> = listed.stdout.lines().collect();
    assert!(
        lines.contains(&format!("{plain} | open | Paint the shed").as_str()),
        "{listed:?}"
    );
    assert!(
        lines.contains(
            &format!("{named} | active | Mend the garden gate | name Gate | held by ana").as_str()
        ),
        "{listed:?}"
    );
    let all = said(&sandbox, "bo", 0, &["list", "--all"])?;
    assert!(
        all.stdout
            .contains("Mend the garden gate | name Gate | drawer home | held by ana"),
        "{all:?}"
    );
    let found = said(&sandbox, "bo", 0, &["search", "garden"])?;
    assert!(found.stdout.contains("| name Gate"), "{found:?}");
    Ok(())
}

// a name of more than 32 letters, a blank one, or a description that is blank or longer than 600 letters is a
// badly written command: nothing is opened. The letters are counted as letters and not as bytes.
#[test]
fn a_name_or_a_description_that_does_not_fit_opens_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let open = |extra: &[&str]| {
        let mut args = vec!["open", "--why", "x"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--", "Another task"]);
        run(&sandbox, "ana", &args)
    };
    let too_long = open(&["--name", &"n".repeat(33)])?;
    assert_eq!(too_long.code, 2, "{too_long:?}");
    assert!(too_long.stderr.contains("32"), "{too_long:?}");
    let letters = open(&["--name", &"\u{f1}".repeat(33)])?;
    assert_eq!(letters.code, 2, "{letters:?}");
    assert!(letters.stderr.contains("32"), "{letters:?}");
    let blank = open(&["--name", "   "])?;
    assert_eq!(blank.code, 2, "{blank:?}");
    assert!(blank.stderr.contains("blank"), "{blank:?}");
    let blank = open(&["--description", ""])?;
    assert_eq!(blank.code, 2, "{blank:?}");
    let long = open(&["--description", &"d".repeat(601)])?;
    assert_eq!(long.code, 2, "{long:?}");
    assert!(long.stderr.contains("600"), "{long:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 0);
    let fits = open(&[
        "--name",
        &"\u{f1}".repeat(32),
        "--description",
        &"d".repeat(600),
    ])?;
    assert_eq!(fits.code, 0, "{fits:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 1);
    Ok(())
}

// what is written in a name or a description is data: a line break does not fake another line.
#[test]
fn a_line_break_in_a_name_or_a_description_does_not_fake_a_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let opened = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "x",
            "--name",
            "Gate\nfake | open | Fake",
            "--description",
            "Plan\nfake line",
            "--",
            "Mend the gate",
        ],
    )?;
    let id = opened_id(&opened);
    let shown = said(&sandbox, "bo", 0, &["show", &id])?;
    let listed = said(&sandbox, "bo", 0, &["list"])?;
    for out in [&shown, &listed] {
        assert!(
            out.stdout.lines().all(|line| !line.starts_with("fake")),
            "{out:?}"
        );
    }
    assert!(
        shown.stdout.contains("name: Gate\\nfake | open | Fake\n"),
        "{shown:?}"
    );
    assert!(
        shown.stdout.contains("description: Plan\\nfake line\n"),
        "{shown:?}"
    );
    Ok(())
}
