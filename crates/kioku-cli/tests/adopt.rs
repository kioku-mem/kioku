//! Adopting another agent's memory, and replacing one: the memory of another is copied, never touched.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wk:worker"])?;
    sandbox.save("ana", "knowledge", "Shared note", "body by the first agent")?;
    Ok(sandbox)
}

fn run(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    sandbox.kioku(args).agent(agent).run()
}

fn replace(
    sandbox: &Sandbox,
    agent: &str,
    number: &str,
    title: &str,
) -> Result<Out, Box<dyn Error>> {
    run(
        sandbox,
        agent,
        &[
            "supersede",
            number,
            "--reason",
            "Corrected",
            "--",
            title,
            "a new body",
        ],
    )
}

fn text(sandbox: &Sandbox, sql: &str) -> Result<String, Box<dyn Error>> {
    Ok(sandbox
        .raw()?
        .query_row(&format!("SELECT CAST(({sql}) AS TEXT)"), [], |row| {
            row.get(0)
        })?)
}

fn memories(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    text(sandbox, "SELECT count(*) FROM memory")
}

// adopting copies the memory to the caller with its origin, once; the original is left as it was.
#[test]
fn adopting_copies_to_your_name_with_its_origin_and_leaves_the_original() -> TestResult {
    let sandbox = ready()?;
    let out = run(&sandbox, "bo", &["adopt", "1"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.starts_with("saved #2 "), "{out:?}");
    assert_eq!(
        text(
            &sandbox,
            "SELECT owner || '|' || state || '|' || kind || '|' || drawer || '|' || title || '|' || body || '|' || origin FROM memory WHERE id = 2"
        )?,
        "bo|current|knowledge|home|Shared note|body by the first agent|adopted:ana#1"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT owner || '|' || state FROM memory WHERE id = 1"
        )?,
        "ana|current"
    );
    let shown = run(&sandbox, "bo", &["show", "2"])?;
    assert!(
        shown.stdout.contains("origin: adopted:ana#1\n"),
        "{shown:?}"
    );
    Ok(())
}

// what is yours is not adopted, and what was adopted already is not adopted twice; the answer names your copy of today.
#[test]
fn your_own_and_what_you_already_adopted_are_not_adopted() -> TestResult {
    let sandbox = ready()?;
    let own = run(&sandbox, "ana", &["adopt", "1"])?;
    assert_eq!(own.code, 1, "{own:?}");
    assert!(own.stderr.contains("yours"), "{own:?}");
    assert_eq!(memories(&sandbox)?, "1");
    assert_eq!(run(&sandbox, "bo", &["adopt", "1"])?.code, 0);
    let twice = run(&sandbox, "bo", &["adopt", "1"])?;
    assert_eq!(twice.code, 1, "{twice:?}");
    assert!(twice.stderr.contains("#2"), "{twice:?}");
    assert_eq!(memories(&sandbox)?, "2");
    let mine = run(&sandbox, "bo", &["adopt", "2"])?;
    assert_eq!(mine.code, 1, "{mine:?}");
    assert_eq!(replace(&sandbox, "bo", "2", "Copy rewritten")?.code, 0);
    let later = run(&sandbox, "bo", &["adopt", "1"])?;
    assert_eq!(later.code, 1, "{later:?}");
    assert!(later.stderr.contains("#3"), "{later:?}");
    let own_old = run(&sandbox, "bo", &["adopt", "2"])?;
    assert!(own_old.stderr.contains("#3"), "{own_old:?}");
    assert_eq!(memories(&sandbox)?, "3");
    Ok(())
}

// a replaced memory is not adopted; the answer says which one counts today.
#[test]
fn a_replaced_memory_is_not_adopted_and_the_answer_names_the_one_that_counts() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(replace(&sandbox, "ana", "1", "Second")?.code, 0);
    assert_eq!(replace(&sandbox, "ana", "2", "Third")?.code, 0);
    let out = run(&sandbox, "bo", &["adopt", "1"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("#3"), "{out:?}");
    assert_eq!(memories(&sandbox)?, "3");
    let gone = run(&sandbox, "bo", &["adopt", "99"])?;
    assert_eq!(gone.code, 1, "{gone:?}");
    assert!(gone.stderr.contains("kioku search"), "{gone:?}");
    let usage = run(&sandbox, "bo", &["adopt"])?;
    assert_eq!(usage.code, 2, "{usage:?}");
    let worker = run(&sandbox, "wk", &["adopt", "3"])?;
    assert_eq!(worker.code, 1, "{worker:?}");
    assert!(worker.stderr.contains("worker"), "{worker:?}");
    Ok(())
}

// replacing the memory of another agent copies it with its origin and replaces the copy; theirs stays current.
#[test]
fn replacing_the_memory_of_another_copies_it_and_replaces_the_copy() -> TestResult {
    let sandbox = ready()?;
    let out = replace(&sandbox, "bo", "1", "Shared note fixed")?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.stdout,
        "saved #3 | drawer home | loose | kind knowledge | supersedes #2\nnames: none of its words is a thing of the map\n"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT owner || ' ' || state FROM memory WHERE id = 1"
        )?,
        "ana current"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT owner || ' ' || state || ' ' || origin FROM memory WHERE id = 2"
        )?,
        "bo superseded adopted:ana#1"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT owner || ' ' || state FROM memory WHERE id = 3"
        )?,
        "bo current"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT old || ' ' || new || ' ' || agent FROM supersession"
        )?,
        "2 3 bo"
    );
    Ok(())
}

// if you had adopted it, your copy of today is replaced and no second copy is made.
#[test]
fn replacing_what_you_adopted_replaces_your_copy_of_today() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(run(&sandbox, "bo", &["adopt", "1"])?.code, 0);
    let first = replace(&sandbox, "bo", "1", "Fixed once")?;
    assert_eq!(
        first.stdout,
        "saved #3 | drawer home | loose | kind knowledge | supersedes #2\nnames: none of its words is a thing of the map\n",
        "{first:?}"
    );
    let second = replace(&sandbox, "bo", "1", "Fixed twice")?;
    assert_eq!(
        second.stdout,
        "saved #4 | drawer home | loose | kind knowledge | supersedes #3\nnames: none of its words is a thing of the map\n",
        "{second:?}"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT count(*) FROM memory WHERE origin = 'adopted:ana#1'"
        )?,
        "1"
    );
    assert_eq!(
        text(&sandbox, "SELECT state FROM memory WHERE id = 1")?,
        "current"
    );
    Ok(())
}

// replacing another's memory that is already replaced names the one that counts and leaves no copy behind.
#[test]
fn replacing_the_replaced_memory_of_another_leaves_no_copy_behind() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(replace(&sandbox, "ana", "1", "Second")?.code, 0);
    let out = replace(&sandbox, "bo", "1", "Third")?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("#2"), "{out:?}");
    assert_eq!(memories(&sandbox)?, "2");
    Ok(())
}

// an archived memory is neither adopted nor replaced: the owner decides what happens to it.
#[test]
fn an_archived_memory_is_neither_adopted_nor_replaced() -> TestResult {
    let sandbox = ready()?;
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER memory_keep")?;
    raw.execute_batch("UPDATE memory SET state = 'archived' WHERE id = 1")?;
    let adopt = run(&sandbox, "bo", &["adopt", "1"])?;
    assert_eq!(adopt.code, 1, "{adopt:?}");
    assert!(adopt.stderr.contains("archived"), "{adopt:?}");
    let replace = replace(&sandbox, "ana", "1", "Rewritten")?;
    assert_eq!(replace.code, 1, "{replace:?}");
    assert!(replace.stderr.contains("archived"), "{replace:?}");
    assert_eq!(memories(&sandbox)?, "1");
    Ok(())
}
