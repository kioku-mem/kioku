//! The history of a memory and what show says about replacements.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    sandbox.save("ana", "lesson", "Old title", "SECRETBODY one")?;
    Ok(sandbox)
}

fn run(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    sandbox.kioku(args).agent(agent).run()
}

fn replace(sandbox: &Sandbox, agent: &str, number: &str, reason: &str) -> TestResult {
    let out = run(
        sandbox,
        agent,
        &[
            "supersede",
            number,
            "--reason",
            reason,
            "--",
            "Next title",
            "SECRETBODY next",
        ],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

// the history lists the steps from the oldest to today, with who, when and why, and never the text.
#[test]
fn the_history_tells_the_chain_from_the_oldest_to_today_without_the_bodies() -> TestResult {
    let sandbox = ready()?;
    replace(&sandbox, "ana", "1", "first reason")?;
    replace(&sandbox, "ana", "2", "second reason")?;
    for number in ["1", "2", "3"] {
        let out = run(&sandbox, "bo", &["history", number])?;
        assert_eq!(out.code, 0, "{out:?}");
        let first = out.stdout.find("first reason").unwrap_or(usize::MAX);
        let second = out.stdout.find("second reason").unwrap_or(0);
        assert!(first < second, "{number}: {out:?}");
        assert!(out.stdout.contains("#1 -> #2 | ana | 20"), "{out:?}");
        assert!(out.stdout.contains("#2 -> #3 | ana | 20"), "{out:?}");
        assert!(out.stdout.contains("valid today: #3"), "{out:?}");
        assert!(!out.stdout.contains("SECRETBODY"), "{out:?}");
        assert!(!out.stdout.contains("Old title"), "{out:?}");
    }
    Ok(())
}

// a memory never replaced says so; a merged one lists every step that led to it.
#[test]
fn a_memory_with_no_replacements_says_so_and_a_merge_lists_every_step() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Two", "body two")?;
    let alone = run(&sandbox, "ana", &["history", "1"])?;
    assert_eq!(alone.code, 0, "{alone:?}");
    assert!(alone.stdout.contains("no replacements"), "{alone:?}");
    let merged = run(
        &sandbox,
        "ana",
        &[
            "supersede",
            "1",
            "--merge",
            "2",
            "--reason",
            "same thing",
            "--",
            "One and two",
            "merged",
        ],
    )?;
    assert_eq!(merged.code, 0, "{merged:?}");
    let out = run(&sandbox, "ana", &["history", "3"])?;
    assert!(out.stdout.contains("#1 -> #3"), "{out:?}");
    assert!(out.stdout.contains("#2 -> #3"), "{out:?}");
    assert!(out.stdout.contains("valid today: #3"), "{out:?}");
    let old = run(&sandbox, "ana", &["history", "2"])?;
    assert!(old.stdout.contains("#2 -> #3"), "{old:?}");
    assert!(old.stdout.contains("valid today: #3"), "{old:?}");
    Ok(())
}

// what does not exist points at search; a bad number is badly written.
#[test]
fn the_history_of_what_does_not_exist_points_at_search() -> TestResult {
    let sandbox = ready()?;
    let out = run(&sandbox, "ana", &["history", "99"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("kioku search"), "{out:?}");
    assert_eq!(run(&sandbox, "ana", &["history", "x"])?.code, 2);
    assert_eq!(run(&sandbox, "ana", &["history"])?.code, 2);
    Ok(())
}

// show says by which memory a replaced one was replaced, why and which one counts today; and what a new one replaced.
#[test]
fn show_says_what_replaced_what_and_which_counts_today() -> TestResult {
    let sandbox = ready()?;
    replace(&sandbox, "ana", "1", "It changed in spring")?;
    replace(&sandbox, "ana", "2", "It changed again")?;
    let old = run(&sandbox, "bo", &["show", "1"])?;
    assert!(old.stdout.contains("state: superseded\n"), "{old:?}");
    assert!(old.stdout.contains("superseded by: #2\n"), "{old:?}");
    assert!(
        old.stdout.contains("reason: It changed in spring\n"),
        "{old:?}"
    );
    assert!(old.stdout.contains("valid today: #3\n"), "{old:?}");
    assert!(old.stdout.contains("SECRETBODY one"), "{old:?}");
    let new = run(&sandbox, "bo", &["show", "3"])?;
    assert!(new.stdout.contains("supersedes: #2\n"), "{new:?}");
    assert!(!new.stdout.contains("superseded by"), "{new:?}");
    assert!(!new.stdout.contains("valid today"), "{new:?}");
    Ok(())
}

// a merge is named in show with every memory it replaced, in order of number.
#[test]
fn show_names_every_memory_a_merge_replaced() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Two", "body two")?;
    let merged = run(
        &sandbox,
        "ana",
        &[
            "supersede",
            "2",
            "--merge",
            "1",
            "--reason",
            "same",
            "--",
            "Merged",
            "merged body",
        ],
    )?;
    assert_eq!(merged.code, 0, "{merged:?}");
    let out = run(&sandbox, "ana", &["show", "3"])?;
    assert!(out.stdout.contains("supersedes: #1, #2\n"), "{out:?}");
    Ok(())
}

// the reason is text written by a person: it is shown with its control characters escaped.
#[test]
fn a_reason_with_control_characters_is_shown_escaped() -> TestResult {
    let sandbox = ready()?;
    replace(&sandbox, "ana", "1", "bad \u{1b}[31m reason\nsecond line")?;
    for args in [["show", "1"], ["history", "1"]] {
        let out = run(&sandbox, "bo", &args)?;
        assert!(!out.stdout.contains('\u{1b}'), "{out:?}");
        assert!(
            out.stdout.contains("\\u{1b}[31m reason\\nsecond line"),
            "{out:?}"
        );
    }
    Ok(())
}
