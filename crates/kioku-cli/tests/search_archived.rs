//! Searching what no longer counts: a replaced memory leads to the one that counts today, and an archived one is found
//! only when it is asked for.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult, numbers};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    Ok(sandbox)
}

fn search(sandbox: &Sandbox, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut all = vec!["search"];
    all.extend(args);
    let out = sandbox.kioku(&all).agent("ana").run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(out)
}

fn set_state(sandbox: &Sandbox, number: i64, state: &str) -> TestResult {
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS memory_keep")?;
    raw.execute(
        "UPDATE memory SET state = ?2 WHERE id = ?1",
        (number, state),
    )?;
    Ok(())
}

// a word that only a replaced memory has still finds it, and it says which one counts today.
#[test]
fn an_old_word_leads_to_the_memory_that_counts_today() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Kerosene stove", "It heats the shed.")?;
    let replaced = sandbox
        .kioku(&[
            "supersede",
            "1",
            "--reason",
            "a new one",
            "--",
            "Electric stove",
            "It heats the shed now.",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(replaced.code, 0, "{replaced:?}");
    let old = search(&sandbox, &["kerosene"])?;
    assert_eq!(numbers(&old), [1], "{old:?}");
    assert!(
        old.stdout.contains("the one that counts today is #2"),
        "{old:?}"
    );
    let both = search(&sandbox, &["stove"])?;
    assert_eq!(numbers(&both), [2, 1], "{both:?}");
    let one = search(&sandbox, &["--limit", "1", "stove"])?;
    assert_eq!(numbers(&one), [2], "{one:?}");
    Ok(())
}

// an archived memory does not come in a search of every day, not even counted; with --archived it does.
#[test]
fn an_archived_memory_comes_only_when_it_is_asked_for() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Zebra crossing", "On the main road.")?;
    sandbox.save("ana", "lesson", "Zebra stable", "By the river.")?;
    set_state(&sandbox, 1, "archived")?;
    let daily = search(&sandbox, &["zebra"])?;
    assert_eq!(numbers(&daily), [2], "{daily:?}");
    assert!(!daily.stdout.contains("more"), "{daily:?}");
    let asked = search(&sandbox, &["--archived", "zebra"])?;
    assert_eq!(numbers(&asked), [2, 1], "{asked:?}");
    assert!(
        asked.stdout.contains("| archived | Zebra crossing"),
        "{asked:?}"
    );
    Ok(())
}

// what was replaced by a memory that was archived later leads to nothing that counts, so it goes with it; when the archive
// is asked for it comes, and it does not say that the archived one counts today.
#[test]
fn what_an_archived_memory_replaced_goes_with_it() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Kerosene stove", "It heats the shed.")?;
    for (old, title) in [("1", "Gas stove"), ("2", "Electric stove")] {
        let out = sandbox
            .kioku(&[
                "supersede",
                old,
                "--reason",
                "a new one",
                "--",
                title,
                "Heat.",
            ])
            .agent("ana")
            .run()?;
        assert_eq!(out.code, 0, "{out:?}");
    }
    assert_eq!(numbers(&search(&sandbox, &["kerosene"])?), [1]);
    set_state(&sandbox, 3, "archived")?;
    let daily = search(&sandbox, &["stove"])?;
    assert!(daily.stdout.contains("nothing found"), "{daily:?}");
    let asked = search(&sandbox, &["--archived", "stove"])?;
    let mut all = numbers(&asked);
    all.sort_unstable();
    assert_eq!(all, [1, 2, 3], "{asked:?}");
    assert!(!asked.stdout.contains("counts today"), "{asked:?}");
    Ok(())
}

// asking for the archive is answered even when the memories that count are enough to fill the answer.
#[test]
fn what_counts_does_not_push_out_the_archive_that_was_asked_for() -> TestResult {
    let sandbox = ready()?;
    for title in ["Zebra one", "Zebra two", "Zebra three", "Zebra four"] {
        sandbox.save("ana", "lesson", title, &format!("The body of {title}."))?;
    }
    set_state(&sandbox, 1, "archived")?;
    let asked = search(&sandbox, &["--archived", "--limit", "2", "zebra"])?;
    let found = numbers(&asked);
    assert_eq!(found.len(), 2, "{asked:?}");
    assert_eq!(found.last(), Some(&1), "{asked:?}");
    assert!(asked.stdout.contains("2 more"), "{asked:?}");
    Ok(())
}
