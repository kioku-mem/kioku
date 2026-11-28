//! Where a pinned memory lives, said wherever the memory shows up: its card, a search, a task that holds it and the
//! history of its chain of replacements.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/pins.rs"]
mod pins;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use pins::save;
use tasks::{open, ready, said};

fn lines_with(text: &str, start: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with(start))
        .map(str::to_owned)
        .collect()
}

fn pin(sandbox: &harness::Sandbox, agent: &str, number: i64, paper: &str) -> TestResult {
    said(sandbox, agent, 0, &["pin", &number.to_string(), paper])?;
    Ok(())
}

// the card of a pinned memory says where it lives, before the title, and only the newest paper; one that is not
// pinned says nothing of the kind.
#[test]
fn the_card_says_where_the_rule_lives_before_the_title() -> TestResult {
    let (sandbox, _) = ready()?;
    let pinned = save(&sandbox, "ana", "Hinges")?;
    let loose = save(&sandbox, "ana", "Latch")?;
    pin(&sandbox, "ana", pinned, "docs/gate.md")?;
    pin(&sandbox, "ana", pinned, "docs/gate-v2.md")?;
    let card = said(&sandbox, "bo", 0, &["show", &pinned.to_string()])?.stdout;
    assert_eq!(
        lines_with(&card, "lives in:"),
        ["lives in: docs/gate-v2.md"]
    );
    let at = card.lines().position(|line| line.starts_with("lives in:"));
    let title = card.lines().position(|line| line.starts_with("title:"));
    assert!(at < title && at.is_some(), "{card}");
    assert!(!card.contains("docs/gate.md"), "{card}");
    let plain = said(&sandbox, "bo", 0, &["show", &loose.to_string()])?.stdout;
    assert!(!plain.contains("lives in"), "{plain}");
    Ok(())
}

// a search says where a pinned memory lives at the end of its line, and leaves the others as they were.
#[test]
fn a_search_says_where_a_pinned_memory_lives() -> TestResult {
    let (sandbox, _) = ready()?;
    let pinned = save(&sandbox, "ana", "Hinges of the gate")?;
    save(&sandbox, "ana", "Latch of the gate")?;
    pin(&sandbox, "ana", pinned, "docs/gate.md")?;
    let found = said(&sandbox, "bo", 0, &["search", "gate"])?.stdout;
    let heads = lines_with(&found, "#");
    assert_eq!(heads.len(), 2, "{found}");
    let with = heads
        .iter()
        .filter(|line| line.contains("lives in"))
        .count();
    assert_eq!(with, 1, "{found}");
    assert!(
        heads
            .iter()
            .any(|line| line.contains("Hinges") && line.ends_with(" | lives in docs/gate.md")),
        "{found}"
    );
    Ok(())
}

// a task that holds a pinned memory says it in the line of the memory, with its body and as a line of the index.
#[test]
fn a_task_says_where_the_memories_it_holds_live() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Mend the gate")?;
    let kept = said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &id,
            "--kind",
            "decision",
            "--",
            "Latch",
            "Fit it at hip height",
        ],
    )?;
    let number: i64 = kept.stdout["saved #".len()..]
        .split(' ')
        .next()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0);
    pin(&sandbox, "ana", number, "docs/latch.md")?;
    let shown = said(&sandbox, "bo", 0, &["show", &id])?.stdout;
    assert!(
        lines_with(&shown, "#")
            .iter()
            .any(|line| line.ends_with(" | lives in docs/latch.md")),
        "{shown}"
    );
    let taken = said(&sandbox, "bo", 0, &["take", &id])?.stdout;
    assert!(
        lines_with(&taken, "#")
            .iter()
            .any(|line| line.ends_with(" | lives in docs/latch.md")),
        "{taken}"
    );
    for n in 0..10 {
        said(
            &sandbox,
            "ana",
            0,
            &[
                "save",
                "--task",
                &id,
                "--kind",
                "lesson",
                "--new",
                "--",
                &format!("Filler {n}"),
                "Some filler",
            ],
        )?;
    }
    let indexed = said(&sandbox, "bo", 0, &["show", &id])?.stdout;
    assert!(
        lines_with(&indexed, "#")
            .iter()
            .any(|line| line.ends_with(" | lives in docs/latch.md")),
        "{indexed}"
    );
    assert_eq!(
        lines_with(&indexed, "#")
            .iter()
            .filter(|line| line.contains("lives in"))
            .count(),
        1
    );
    Ok(())
}

// the history of a memory has a line for each pin, the oldest first, and pinning twice leaves two lines.
#[test]
fn the_history_has_a_line_for_each_pin() -> TestResult {
    let (sandbox, _) = ready()?;
    let n = save(&sandbox, "ana", "Hinges")?;
    let loose = save(&sandbox, "ana", "Latch")?;
    pin(&sandbox, "ana", n, "docs/gate.md")?;
    pin(&sandbox, "ana", n, "docs/gate-v2.md")?;
    let told = said(&sandbox, "bo", 0, &["history", &n.to_string()])?.stdout;
    let pins = lines_with(&told, &format!("#{n} pinned | ana | "));
    assert_eq!(pins.len(), 2, "{told}");
    assert!(
        pins[0].ends_with(" | docs/gate.md") && pins[1].ends_with(" | docs/gate-v2.md"),
        "{told}"
    );
    let date = pins[0].split(" | ").nth(2).unwrap_or("");
    assert!(
        date.len() == 24 && date.ends_with('Z') && date.contains('T'),
        "{told}"
    );
    let none = said(&sandbox, "bo", 0, &["history", &loose.to_string()])?.stdout;
    assert!(!none.contains("pinned"), "{none}");
    Ok(())
}
