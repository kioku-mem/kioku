//! The origin of a memory: what is accepted when saving, what show says, and searching by an old-store number.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult, numbers};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    Ok(sandbox)
}

fn save_with(
    sandbox: &Sandbox,
    agent: &str,
    origin: &str,
    title: &str,
) -> Result<Out, Box<dyn Error>> {
    sandbox
        .kioku(&[
            "save", "--kind", "lesson", "--origin", origin, "--", title, "A body",
        ])
        .agent(agent)
        .run()
}

fn count(sandbox: &Sandbox) -> Result<i64, Box<dyn Error>> {
    Ok(sandbox
        .raw()?
        .query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?)
}

// saving with an old-store number keeps it and show says it; without one there is no origin line.
#[test]
fn a_good_origin_is_kept_and_show_says_it() -> TestResult {
    let sandbox = ready()?;
    let saved = save_with(&sandbox, "ana", "engram:5199", "Imported")?;
    assert_eq!(saved.code, 0, "{saved:?}");
    assert_eq!(
        saved.stdout,
        "saved #1 | drawer home | loose | kind lesson\nnames: none of its words is a thing of the map\n"
    );
    sandbox.save("ana", "lesson", "Plain", "A plain body")?;
    let with = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert!(with.stdout.contains("origin: engram:5199\n"), "{with:?}");
    let without = sandbox.kioku(&["show", "2"]).agent("ana").run()?;
    assert!(!without.stdout.contains("origin"), "{without:?}");
    let longest = save_with(&sandbox, "ana", "engram:123456789012345678", "Eighteen")?;
    assert_eq!(longest.code, 0, "{longest:?}");
    Ok(())
}

// any other origin is refused, the answer points at adopting, and nothing is saved.
#[test]
fn any_other_origin_is_refused_and_points_at_adopting() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Something", "To adopt")?;
    let before = count(&sandbox)?;
    for bad in [
        "foo:1",
        "engram:abc",
        "ENGRAM:1",
        "engram: 1",
        "engram:",
        "",
        "engram:1234567890123456789",
        "adopted:ana#1",
        "engram:1\nengram:2",
    ] {
        let out = save_with(&sandbox, "bo", bad, "Bad origin")?;
        assert_eq!(out.code, 1, "{bad:?}: {out:?}");
        assert!(out.stderr.contains("kioku adopt"), "{bad:?}: {out:?}");
        assert!(
            !out.stderr.contains('\n') || out.stderr.matches('\n').count() == 1,
            "{out:?}"
        );
        assert_eq!(count(&sandbox)?, before, "{bad:?}");
    }
    Ok(())
}

// the same owner does not repeat an origin that is current; another owner can; a replaced one can be saved again.
#[test]
fn an_origin_is_not_repeated_by_its_owner_while_it_is_current() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(save_with(&sandbox, "ana", "engram:77", "First")?.code, 0);
    let twice = save_with(&sandbox, "ana", "engram:77", "Second")?;
    assert_eq!(twice.code, 1, "{twice:?}");
    assert!(twice.stderr.contains("#1"), "{twice:?}");
    assert_eq!(count(&sandbox)?, 1);
    let other = save_with(&sandbox, "bo", "engram:77", "Other owner")?;
    assert_eq!(other.code, 0, "{other:?}");
    sandbox.save("ana", "lesson", "Replacement", "Replaces the first")?;
    sandbox.raw()?.execute_batch(
        "INSERT INTO supersession (old, new, agent, reason) VALUES (1, 3, 'ana', 'rewritten')",
    )?;
    let again = save_with(&sandbox, "ana", "engram:77", "Third")?;
    assert_eq!(again.code, 0, "{again:?}");
    Ok(())
}

// the origin of what is written does not change.
#[test]
fn the_origin_of_a_written_memory_does_not_change() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(save_with(&sandbox, "ana", "engram:5", "Imported")?.code, 0);
    let raw = sandbox.raw()?;
    let outcome = raw.execute_batch("UPDATE memory SET origin = 'engram:6' WHERE id = 1");
    assert!(
        outcome
            .err()
            .is_some_and(|e| e.to_string().contains("a memory cannot be changed")),
        "the origin was changed"
    );
    Ok(())
}

// searching the bare form finds the memories with that origin, wherever they are, replaced ones included.
#[test]
fn searching_an_old_store_number_finds_that_origin_in_any_drawer() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(
        save_with(&sandbox, "ana", "engram:5199", "In the home drawer")?.code,
        0
    );
    sandbox.add_drawer("docs", "docs")?;
    let docs = sandbox
        .kioku(&[
            "save",
            "--drawer",
            "docs",
            "--kind",
            "lesson",
            "--origin",
            "engram:77",
            "--",
            "In the docs drawer",
            "A body",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(docs.code, 0, "{docs:?}");
    for typed in ["engram:5199", "ENGRAM:5199", "  engram:5199 "] {
        let out = sandbox.kioku(&["search", "--", typed]).agent("bo").run()?;
        assert_eq!(out.code, 0, "{typed:?}: {out:?}");
        assert_eq!(numbers(&out), [1], "{typed:?}: {out:?}");
    }
    let far = sandbox.kioku(&["search", "engram:77"]).agent("bo").run()?;
    assert_eq!(numbers(&far), [2], "{far:?}");
    assert!(far.stdout.contains("drawer docs"), "{far:?}");
    let one = sandbox
        .kioku(&["search", "--drawer", "home", "engram:77"])
        .agent("bo")
        .run()?;
    assert_eq!(numbers(&one), Vec::<i64>::new(), "{one:?}");
    sandbox.raw()?.execute_batch(
        "INSERT INTO supersession (old, new, agent, reason) VALUES (2, 1, 'ana', 'merged')",
    )?;
    let again = save_with(&sandbox, "bo", "engram:77", "Same number, another owner")?;
    assert_eq!(again.code, 0, "{again:?}");
    let all = sandbox.kioku(&["search", "engram:77"]).agent("bo").run()?;
    assert_eq!(numbers(&all), [3, 2], "{all:?}");
    Ok(())
}

// nothing found is said and is not a failure; any other shape is a search by words.
#[test]
fn only_the_bare_form_is_a_search_by_origin() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(
        save_with(&sandbox, "ana", "engram:5199", "Imported note")?.code,
        0
    );
    sandbox.save(
        "ana",
        "lesson",
        "Number 5199",
        "The text says 5199 and engram",
    )?;
    let none = sandbox.kioku(&["search", "engram:42"]).agent("bo").run()?;
    assert_eq!(none.code, 0, "{none:?}");
    assert!(
        none.stdout.contains("nothing found with origin engram:42"),
        "{none:?}"
    );
    let number = sandbox.kioku(&["search", "5199"]).agent("bo").run()?;
    assert_eq!(numbers(&number), [2], "{number:?}");
    let words = sandbox
        .kioku(&["search", "engram:5199", "note"])
        .agent("bo")
        .run()?;
    // `engram:5199` is a group of two words, looked for as a phrase: the body that says `5199 and engram` is not it
    assert_eq!(numbers(&words), [1], "{words:?}");
    assert!(!words.stdout.contains("origin"), "{words:?}");
    let apart = sandbox
        .kioku(&["search", "engram", "5199", "note"])
        .agent("bo")
        .run()?;
    assert_eq!(numbers(&apart).len(), 2, "{apart:?}");
    let long = sandbox
        .kioku(&["search", "engram:1234567890123456789"])
        .agent("bo")
        .run()?;
    assert!(!long.stdout.contains("with origin"), "{long:?}");
    Ok(())
}
