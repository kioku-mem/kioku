//! `kioku take <task>` shows what is worth knowing when starting: the note that says where it stood, the decisions
//! that were taken and the newest current memories, and nothing at all of the inside when the take is refused.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult, numbers};
use tasks::{open, ready, said};

fn put(
    sandbox: &Sandbox,
    task: &str,
    kind: &str,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "save", "--task", task, "--kind", kind, "--new", "--", title, body,
        ],
    )?;
    let number = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default();
    Ok(number.parse()?)
}

fn line_of(out: &Out, start: &str) -> Option<usize> {
    out.stdout.lines().position(|line| line.starts_with(start))
}

// a task with no memories answers what it always answered, in one line.
#[test]
fn a_task_with_no_memories_answers_in_one_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let out = said(&sandbox, "ana", 0, &["take", &fence])?;
    assert_eq!(out.stdout, format!("taken {fence}: Paint the fence\n"));
    Ok(())
}

// the decisions come first, under their heading, and then the five newest current memories of the others, newest
// first, without the replaced one; each with its header and the start of its body; and what did not fit is counted.
#[test]
fn decisions_come_first_and_then_the_newest_five_of_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    let decision = put(
        &sandbox,
        &roof,
        "decision",
        "Slate, not tin",
        "The roof gets slate",
    )?;
    let mut lessons = Vec::new();
    for n in 1..=7 {
        lessons.push(put(
            &sandbox,
            &roof,
            "lesson",
            &format!("Roof lesson {n}"),
            &format!("roof lesson body {n}"),
        )?);
    }
    let fixed = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &lessons[1].to_string(),
            "--reason",
            "Better",
            "--",
            "Roof lesson 2",
            "roof lesson body 2, fixed",
        ],
    )?;
    let fixed: i64 = fixed
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .parse()?;
    let out = said(&sandbox, "ana", 0, &["take", &roof])?;
    assert!(
        out.stdout
            .starts_with(&format!("taken {roof}: Mend the roof\n")),
        "{out:?}"
    );
    assert_eq!(
        numbers(&out),
        [
            decision, fixed, lessons[6], lessons[5], lessons[4], lessons[3]
        ],
        "{out:?}"
    );
    assert!(
        line_of(&out, "decisions") < line_of(&out, &format!("#{decision} ")),
        "{out:?}"
    );
    assert!(
        line_of(&out, &format!("#{decision} ")) < line_of(&out, &format!("#{fixed} ")),
        "{out:?}"
    );
    assert!(out.stdout.contains("2 more"), "{out:?}");
    assert!(
        out.stdout.contains(&format!("kioku show {roof}")),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line == "> The roof gets slate"),
        "{out:?}"
    );
    assert!(!out.stdout.contains("roof lesson body 1"), "{out:?}");
    assert!(!out.stdout.contains("roof lesson body 2\n"), "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|line| line == "> roof lesson body 2, fixed"),
        "{out:?}"
    );
    Ok(())
}

// the one that is already held shows its decisions and nothing else of the inside.
#[test]
fn holding_it_already_shows_its_decisions() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    let decision = put(
        &sandbox,
        &roof,
        "decision",
        "Slate, not tin",
        "The roof gets slate",
    )?;
    put(&sandbox, &roof, "lesson", "Roof lesson", "roof lesson body")?;
    said(&sandbox, "ana", 0, &["take", &roof])?;
    let out = said(&sandbox, "ana", 0, &["take", &roof])?;
    assert!(
        out.stdout.starts_with(&format!("you already hold {roof}")),
        "{out:?}"
    );
    assert_eq!(numbers(&out), [decision], "{out:?}");
    assert!(!out.stdout.contains("roof lesson body"), "{out:?}");
    Ok(())
}

// the note is the one that parked it or, when somebody left another after, that one with its author.
#[test]
fn the_note_is_the_parking_one_or_the_loose_one_after_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    said(&sandbox, "ana", 0, &["take", &roof])?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &roof, "--note", "Waiting for slate"],
    )?;
    let first = said(&sandbox, "ana", 0, &["take", &roof])?;
    assert!(first.stdout.contains("Waiting for slate"), "{first:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["park", &roof, "--note", "Waiting again"],
    )?;
    said(&sandbox, "bo", 0, &["note", &roof, "The slate arrived"])?;
    let second = said(&sandbox, "ana", 0, &["take", &roof])?;
    assert!(
        second
            .stdout
            .lines()
            .any(|line| line == "note by bo: The slate arrived"),
        "{second:?}"
    );
    assert!(!second.stdout.contains("Waiting again"), "{second:?}");
    Ok(())
}

// a task with no decisions has no section of decisions and, with few memories, no count of more.
#[test]
fn without_decisions_there_is_no_section_and_with_few_no_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let engine = open(&sandbox, "ana", "Tune the engine")?;
    let plugs = put(&sandbox, &engine, "lesson", "Plugs", "The plugs are worn")?;
    let out = said(&sandbox, "ana", 0, &["take", &engine])?;
    assert!(!out.stdout.contains("decisions"), "{out:?}");
    assert_eq!(numbers(&out), [plugs], "{out:?}");
    assert!(!out.stdout.contains(" more"), "{out:?}");
    Ok(())
}

// eight decisions at most, and how many more there are; a take that is refused shows nothing of the inside.
#[test]
fn eight_decisions_at_most_and_a_refused_take_shows_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let attic = open(&sandbox, "ana", "Sweep the attic")?;
    for n in 1..=10 {
        put(
            &sandbox,
            &attic,
            "decision",
            &format!("Attic decision {n}"),
            &format!("attic decision body {n}"),
        )?;
    }
    let out = said(&sandbox, "ana", 0, &["take", &attic])?;
    assert_eq!(numbers(&out).len(), 8, "{out:?}");
    assert!(out.stdout.contains("2 more"), "{out:?}");
    assert!(
        out.stdout.contains(&format!("kioku show {attic}")),
        "{out:?}"
    );
    let held = said(&sandbox, "bo", 1, &["take", &attic])?;
    assert!(!held.all().contains("attic decision"), "{held:?}");
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let tied = said(&sandbox, "tia", 1, &["take", &attic])?;
    assert!(
        !tied.all().contains("attic decision") && !tied.all().contains("Sweep the attic"),
        "{tied:?}"
    );
    Ok(())
}
