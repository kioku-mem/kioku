//! What happens to the pin of a memory when it is replaced or merged: it passes to the new memory, the old one keeps
//! its own, and what was not pinned stays unpinned.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/pins.rs"]
mod pins;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use pins::{pinned, save};
use tasks::{count, open, ready, said, text};

fn number_of(out: &Out) -> i64 {
    out.stdout["saved #".len()..]
        .split(' ')
        .next()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0)
}

fn pin(sandbox: &Sandbox, agent: &str, number: i64, paper: &str) -> TestResult {
    said(sandbox, agent, 0, &["pin", &number.to_string(), paper])?;
    Ok(())
}

fn replace(
    sandbox: &Sandbox,
    agent: &str,
    numbers: &[i64],
    title: &str,
) -> Result<i64, Box<dyn std::error::Error>> {
    let first = numbers.first().copied().unwrap_or(0).to_string();
    let mut args: Vec<String> = vec!["supersede".into(), first];
    for merged in numbers.iter().skip(1) {
        args.extend(["--merge".to_owned(), merged.to_string()]);
    }
    args.extend([
        "--reason".into(),
        "Sharper".into(),
        "--".into(),
        title.into(),
        "A better body".into(),
    ]);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok(number_of(&said(sandbox, agent, 0, &refs)?))
}

fn shown(sandbox: &Sandbox, number: i64) -> Result<String, Box<dyn std::error::Error>> {
    Ok(said(sandbox, "bo", 0, &["show", &number.to_string()])?.stdout)
}

fn lives_in(card: &str) -> Option<String> {
    card.lines()
        .find_map(|line| line.strip_prefix("lives in: "))
        .map(str::to_owned)
}

// replacing a pinned memory pins the new one to the same paper, in the name of whoever replaced it, and the old one
// keeps its pin as history and does not send anyone to pin it again; the history of both says both pins.
#[test]
fn replacing_a_pinned_memory_pins_the_new_one_to_the_same_paper() -> TestResult {
    let (sandbox, _) = ready()?;
    let old = save(&sandbox, "ana", "Rule A")?;
    pin(&sandbox, "ana", old, "docs/a.md")?;
    let new = replace(&sandbox, "ana", &[old], "Rule A second")?;
    assert_eq!(
        lives_in(&shown(&sandbox, new)?).as_deref(),
        Some("docs/a.md")
    );
    let card = shown(&sandbox, old)?;
    assert_eq!(lives_in(&card).as_deref(), Some("docs/a.md"));
    assert!(
        card.contains(&format!("superseded by: #{new}")) && !card.contains("kioku pin"),
        "{card}"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM pin WHERE memory = {new}")
        )?,
        1
    );
    for number in [new, old] {
        let told = said(&sandbox, "bo", 0, &["history", &number.to_string()])?.stdout;
        let lines: Vec<&str> = told
            .lines()
            .filter(|line| line.contains(" pinned | "))
            .collect();
        assert_eq!(lines.len(), 2, "{told}");
        assert!(
            lines[0].starts_with(&format!("#{old} pinned | ana | ")),
            "{told}"
        );
        assert!(
            lines[1].starts_with(&format!("#{new} pinned | ana | ")),
            "{told}"
        );
        assert!(
            told.lines().last().unwrap_or("").starts_with("valid today"),
            "{told}"
        );
    }
    let by = text(
        &sandbox,
        &format!("SELECT agent FROM event WHERE action = 'pinned' AND memory = {new}"),
    )?;
    assert_eq!(by, "ana");
    Ok(())
}

// what was not pinned does not become pinned when it is replaced, and says nothing of pins.
#[test]
fn replacing_a_memory_that_is_not_pinned_pins_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let old = save(&sandbox, "ana", "Rule B")?;
    let new = replace(&sandbox, "ana", &[old], "Rule B revised")?;
    assert!(lives_in(&shown(&sandbox, new)?).is_none());
    assert_eq!(count(&sandbox, "SELECT count(*) FROM pin")?, 0);
    let told = said(&sandbox, "bo", 0, &["history", &new.to_string()])?.stdout;
    assert!(!told.contains("pinned"), "{told}");
    Ok(())
}

// merging: the new memory lives where the memory that is replaced lived, and when that one was not pinned, where the
// first of the merged ones that was pinned lived, in the order they were given.
#[test]
fn a_merge_takes_the_paper_of_the_memory_replaced_and_then_of_the_first_merged() -> TestResult {
    let (sandbox, _) = ready()?;
    let plain = save(&sandbox, "ana", "Rule D")?;
    let pinned_one = save(&sandbox, "ana", "Rule E")?;
    pin(&sandbox, "ana", pinned_one, "docs/e.md")?;
    let merged = replace(&sandbox, "ana", &[plain, pinned_one], "Rule DE")?;
    assert_eq!(
        lives_in(&shown(&sandbox, merged)?).as_deref(),
        Some("docs/e.md")
    );
    // both pinned: the one that is replaced decides, even with a bigger number than the merged one
    let low = save(&sandbox, "ana", "Rule H")?;
    let high = save(&sandbox, "ana", "Rule I")?;
    pin(&sandbox, "ana", low, "docs/h.md")?;
    pin(&sandbox, "ana", high, "docs/i.md")?;
    let both = replace(&sandbox, "ana", &[high, low], "Rule IH")?;
    assert_eq!(
        lives_in(&shown(&sandbox, both)?).as_deref(),
        Some("docs/i.md")
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM pin WHERE memory = {both}")
        )?,
        1
    );
    // the first merged one that is pinned decides, in the order given
    let first = save(&sandbox, "ana", "Rule J")?;
    let second = save(&sandbox, "ana", "Rule K")?;
    let third = save(&sandbox, "ana", "Rule L")?;
    let fourth = save(&sandbox, "ana", "Rule M")?;
    pin(&sandbox, "ana", second, "docs/k.md")?;
    pin(&sandbox, "ana", third, "docs/l.md")?;
    let order = replace(
        &sandbox,
        "ana",
        &[first, fourth, third, second],
        "Rule JMLK",
    )?;
    assert_eq!(
        lives_in(&shown(&sandbox, order)?).as_deref(),
        Some("docs/l.md")
    );
    Ok(())
}

// the memory of a task stays in its task and keeps where it lives.
#[test]
fn a_memory_of_a_task_keeps_its_paper_when_it_is_replaced() -> TestResult {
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
            "lesson",
            "--",
            "Latch",
            "Fit the latch",
        ],
    )?;
    let latch = number_of(&kept);
    pin(&sandbox, "ana", latch, "docs/latch.md")?;
    let second = replace(&sandbox, "ana", &[latch], "Latch v2")?;
    assert_eq!(
        lives_in(&shown(&sandbox, second)?).as_deref(),
        Some("docs/latch.md")
    );
    let card = said(&sandbox, "bo", 0, &["show", &id])?.stdout;
    assert!(
        card.lines()
            .any(|line| line.starts_with(&format!("#{second} "))
                && line.ends_with(" | lives in docs/latch.md")),
        "{card}"
    );
    Ok(())
}

// replacing the pinned memory of another agent replaces the copy that is made for the replacer: the copy is not
// pinned by anybody, so the new memory is not pinned, and the memory of the other agent keeps its paper.
#[test]
fn replacing_the_pinned_memory_of_another_agent_leaves_the_new_one_unpinned() -> TestResult {
    let (sandbox, _) = ready()?;
    let theirs = save(&sandbox, "bo", "Latch")?;
    pin(&sandbox, "bo", theirs, "docs/latch.md")?;
    let new = replace(&sandbox, "ana", &[theirs], "Latch v2")?;
    assert!(lives_in(&shown(&sandbox, new)?).is_none());
    assert_eq!(
        lives_in(&shown(&sandbox, theirs)?).as_deref(),
        Some("docs/latch.md")
    );
    assert_eq!(pinned(&sandbox)?.split(' ').next(), Some("1"));
    Ok(())
}
