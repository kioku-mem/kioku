//! Editing a task from the terminal: the title, the reason and the description change with a reason, the history
//! keeps the text from before, and what does not change anything is refused.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use tasks::{count, opened_id, ready, refused, run, said, text};

fn open_why(
    sandbox: &Sandbox,
    agent: &str,
    why: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(sandbox, agent, 0, &["open", "--why", why, "--", title])?;
    Ok(opened_id(&out))
}

fn history(sandbox: &Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(said(sandbox, "bo", 0, &["history", id])?.stdout)
}

// editing with a reason changes only what is said and leaves the rest; the answer names the task and what changed,
// says what there was before and what there is now, and where the history is.
#[test]
fn editing_changes_what_is_said_and_leaves_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_why(&sandbox, "ana", "The gate sags", "Mend the gate")?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Repair the gate",
            "--reason",
            "Mend was vague",
        ],
    )?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some(format!("edited {id} | title").as_str())
    );
    assert!(out.stdout.contains("Mend the gate"), "{out:?}");
    assert!(out.stdout.contains("Repair the gate"), "{out:?}");
    assert!(
        out.stdout.contains(&format!("kioku history {id}")),
        "{out:?}"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT title || '|' || why FROM task WHERE id = '{id}'")
        )?,
        "Repair the gate|The gate sags"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM event WHERE task = '{id}' AND action = 'edited'")
        )?,
        1
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 1);
    Ok(())
}

// the fields that changed come in the same order whatever order they were given in.
#[test]
fn the_fields_are_told_in_a_fixed_order() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_why(&sandbox, "ana", "The gate sags", "Mend the gate")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--name",
            "Gate",
            "--description",
            "docs/gate.md",
            "--why",
            "It sags a lot",
            "--title",
            "Repair the gate",
            "--reason",
            "All of it",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {id} | title, why, description, name").as_str())
    );
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    for line in [
        "why: It sags a lot",
        "name: Gate",
        "description: docs/gate.md",
    ] {
        assert!(shown.stdout.contains(line), "{shown:?}");
    }
    Ok(())
}

// the history gains a line for each edit, with who edited, the text from before whole and from after of each field
// that changed, and the reason; a long reason of the task is read whole.
#[test]
fn the_history_keeps_who_what_was_before_what_is_now_and_why() -> TestResult {
    let (sandbox, _) = ready()?;
    let long = "reason word ".repeat(60).trim_end().to_owned();
    let id = open_why(&sandbox, "ana", &long, "Paint the shed")?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &id,
            "--why",
            "The barn peels",
            "--title",
            "Paint the barn",
            "--reason",
            "It was the barn",
        ],
    )?;
    let told = history(&sandbox, &id)?;
    let line = told
        .lines()
        .find(|line| line.contains("| bo | edited |"))
        .ok_or("the history has no line for the edit")?;
    for piece in [
        "Paint the shed",
        "Paint the barn",
        long.as_str(),
        "The barn peels",
        "It was the barn",
    ] {
        assert!(line.contains(piece), "{line}");
    }
    let opened = told
        .lines()
        .filter(|line| line.contains("| opened"))
        .count();
    assert_eq!(opened, 1, "{told}");
    Ok(())
}

// a reason is required, and so is something to change; both are badly written commands that name what is missing
// and leave nothing written.
#[test]
fn without_a_reason_or_without_anything_to_change_nothing_is_written() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_why(&sandbox, "ana", "The gate sags", "Mend the gate")?;
    let out = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--title", "Another title"],
    )?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--title", "Another title", "--reason", "  "],
    )?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--reason", "Nothing to change"],
    )?;
    for option in ["--title", "--why", "--description", "--name"] {
        assert!(out.stderr.contains(option), "{option}: {out:?}");
    }
    Ok(())
}

// what the task already says is no change: it is refused and says so, and writes nothing; what is the same in one
// field is left alone when another field changes.
#[test]
fn what_the_task_already_says_changes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_why(&sandbox, "ana", "The gate sags", "Mend the gate")?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Mend the gate",
            "--reason",
            "The same",
        ],
    )?;
    assert!(out.stderr.contains("already"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Mend the gate",
            "--why",
            "The gate sags",
            "--reason",
            "The same two",
        ],
    )?;
    assert!(out.stderr.contains("already"), "{out:?}");
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Mend the gate",
            "--why",
            "It sags",
            "--reason",
            "Only the reason differs",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {id} | why").as_str())
    );
    Ok(())
}

// a title or a reason of the task that is blank is a badly written command, and so is a text too long.
#[test]
fn a_blank_title_or_reason_of_the_task_is_a_badly_written_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_why(&sandbox, "ana", "The gate sags", "Mend the gate")?;
    refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--title", "   ", "--reason", "A blank title"],
    )?;
    refused(
        &sandbox,
        "ana",
        2,
        &[
            "edit",
            &id,
            "--why",
            "",
            "--reason",
            "A blank reason of the task",
        ],
    )?;
    let long = "t".repeat(1_001);
    refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--title", &long, "--reason", "Too long"],
    )?;
    let long = "w".repeat(10_001);
    refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--why", &long, "--reason", "Too long"],
    )?;
    let long = "r".repeat(1_001);
    refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--title", "Fine", "--reason", &long],
    )?;
    Ok(())
}

// the title of another task that is alive is no title for this one, by the rule that opening uses, and it names the
// other; the title of a closed task is free; the same task may change the capitals of its own title.
#[test]
fn a_title_that_another_live_task_has_is_refused() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_why(&sandbox, "ana", "The gate sags", "Repair the gate")?;
    let barn = open_why(&sandbox, "ana", "The barn peels", "Paint the barn")?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &gate,
            "--title",
            "paint  the BARN",
            "--reason",
            "A live sister",
        ],
    )?;
    assert!(out.stderr.contains("already alive"), "{out:?}");
    assert!(out.stderr.contains(&barn), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["close", &barn, "--abandoned", "--reason", "No barn"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &gate,
            "--title",
            "Paint the barn",
            "--reason",
            "The other one is closed",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &gate,
            "--title",
            "PAINT THE BARN",
            "--reason",
            "Capitals only",
        ],
    )?;
    Ok(())
}

// a parent may take the title of its own child, and a child the title of its parent, as a child may be opened with
// the title of its parent.
#[test]
fn the_title_of_its_own_child_or_parent_is_not_the_same_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let parent = open_why(&sandbox, "ana", "Big job", "Build the house")?;
    let child = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &parent,
            "--why",
            "A step",
            "--",
            "Pour the floor",
        ],
    )?;
    let child = opened_id(&child);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &parent,
            "--title",
            "Pour the floor",
            "--reason",
            "Same words as its child",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &child,
            "--title",
            "Pour the slab",
            "--reason",
            "Say it apart",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &child,
            "--title",
            "Pour the floor",
            "--reason",
            "Same words as its parent",
        ],
    )?;
    Ok(())
}

// a task that does not exist is said with its id, and nothing is written.
#[test]
fn a_task_that_does_not_exist_is_said() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            "home-zzzz",
            "--title",
            "Nothing",
            "--reason",
            "No such task",
        ],
    )?;
    assert!(out.stderr.contains("home-zzzz"), "{out:?}");
    Ok(())
}

// searching follows the new title and the new reason and forgets the old ones, with either splitter.
#[test]
fn searching_follows_the_new_text_with_either_splitter() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_why(&sandbox, "ana", "The cellar floods", "Drain the cellar")?;
    let found = |word: &str| -> Result<String, Box<dyn std::error::Error>> {
        let out = said(&sandbox, "ana", 0, &["search", word])?;
        Ok(out
            .stdout
            .lines()
            .filter(|line| line.starts_with(&id))
            .collect::<Vec<_>>()
            .join("|"))
    };
    assert!(!found("cellar")?.is_empty());
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Pump the basement",
            "--why",
            "Water gets in",
            "--reason",
            "Call it what it is",
        ],
    )?;
    assert!(!found("basement")?.is_empty());
    assert!(!found("water")?.is_empty());
    assert!(found("cellar")?.is_empty());
    assert!(found("floods")?.is_empty());
    let set = sandbox
        .kioku(&["admin", "search", "tokenizer", "trigram"])
        .run()?;
    assert_eq!(set.code, 0, "{set:?}");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Pump the cistern",
            "--reason",
            "It is a cistern",
        ],
    )?;
    assert!(!found("cistern")?.is_empty());
    assert!(found("basement")?.is_empty());
    Ok(())
}

// what a person writes is data: a line break in a title, a reason or a name does not fake another line, in the
// answer, in the history or when showing.
#[test]
fn a_line_break_in_what_is_written_does_not_fake_a_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_why(&sandbox, "ana", "The roof leaks", "Fix the roof")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Fix the roof\nfake | ana | edited",
            "--name",
            "Roof\nfake name",
            "--reason",
            "Odd\nfake reason line",
            "--description",
            "Plan\nfake description",
        ],
    )?;
    let told = history(&sandbox, &id)?;
    let shown = said(&sandbox, "bo", 0, &["show", &id])?;
    for text in [&out.stdout, &told, &shown.stdout] {
        assert!(text.lines().all(|line| !line.starts_with("fake")), "{text}");
    }
    assert!(told.contains("Odd\\nfake reason line"), "{told}");
    let again = run(
        &sandbox,
        "ana",
        &[
            "edit",
            &id,
            "--title",
            "Fix the roof\nfake | ana | edited",
            "--reason",
            "Same",
        ],
    )?;
    assert_eq!(again.code, 1, "{again:?}");
    Ok(())
}
