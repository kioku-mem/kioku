//! Merging: one new memory replaces every memory of the list, and nothing is left half done.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    for (title, body) in [
        ("One", "body one"),
        ("Two", "body two"),
        ("Three", "body three"),
    ] {
        sandbox.save("ana", "lesson", title, body)?;
    }
    Ok(sandbox)
}

fn merge(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut all = vec!["supersede"];
    all.extend_from_slice(args);
    all.extend_from_slice(&[
        "--reason",
        "They said the same",
        "--",
        "Merged",
        "merged body",
    ]);
    sandbox.kioku(&all).agent(agent).run()
}

fn text(sandbox: &Sandbox, sql: &str) -> Result<String, Box<dyn Error>> {
    Ok(sandbox
        .raw()?
        .query_row(&format!("SELECT CAST(({sql}) AS TEXT)"), [], |row| {
            row.get(0)
        })?)
}

fn states(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    text(
        sandbox,
        "SELECT group_concat(state, ' ') FROM (SELECT state FROM memory ORDER BY id)",
    )
}

// one new memory replaces both, the line names both in order of number, and a third one is untouched.
#[test]
fn merging_two_leaves_one_new_memory_that_replaces_both() -> TestResult {
    let sandbox = ready()?;
    let out = merge(&sandbox, "ana", &["1", "--merge", "2"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.stdout,
        "saved #4 | drawer home | loose | kind lesson | supersedes #1, #2\nnames: none of its words is a thing of the map\n"
    );
    assert_eq!(states(&sandbox)?, "superseded superseded current current");
    assert_eq!(
        text(&sandbox, "SELECT count(*) FROM supersession WHERE new = 4")?,
        "2"
    );
    assert_eq!(text(&sandbox, "SELECT count(*) FROM memory")?, "4");
    Ok(())
}

#[test]
fn the_numbers_are_named_in_order_whatever_order_they_were_given() -> TestResult {
    let sandbox = ready()?;
    let out = merge(&sandbox, "ana", &["3", "--merge", "1", "--merge", "2"])?;
    assert_eq!(
        out.stdout,
        "saved #4 | drawer home | loose | kind lesson | supersedes #1, #2, #3\nnames: none of its words is a thing of the map\n",
        "{out:?}"
    );
    Ok(())
}

// a memory merged with itself, or listed twice, is badly written.
#[test]
fn a_memory_is_not_merged_with_itself_or_listed_twice() -> TestResult {
    let sandbox = ready()?;
    for args in [
        &["3", "--merge", "3"][..],
        &["1", "--merge", "2", "--merge", "2"],
    ] {
        let out = merge(&sandbox, "ana", args)?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
    }
    assert_eq!(text(&sandbox, "SELECT count(*) FROM memory")?, "3");
    Ok(())
}

// if something of the list is already replaced, the answer names what counts and nothing is saved.
#[test]
fn a_replaced_one_in_the_list_stops_everything_and_names_the_one_that_counts() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(merge(&sandbox, "ana", &["1", "--merge", "2"])?.code, 0);
    let out = merge(&sandbox, "ana", &["3", "--merge", "1"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("#4"), "{out:?}");
    let missing = merge(&sandbox, "ana", &["3", "--merge", "99"])?;
    assert_eq!(missing.code, 1, "{missing:?}");
    assert!(missing.stderr.contains("kioku search"), "{missing:?}");
    assert_eq!(states(&sandbox)?, "superseded superseded current current");
    assert_eq!(text(&sandbox, "SELECT count(*) FROM supersession")?, "2");
    assert_eq!(text(&sandbox, "SELECT count(*) FROM memory")?, "4");
    Ok(())
}

// merging memories of another agent goes through copies of yours; theirs stay current.
#[test]
fn merging_memories_of_another_agent_goes_through_copies() -> TestResult {
    let sandbox = ready()?;
    let out = merge(&sandbox, "bo", &["3", "--merge", "1"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.stdout,
        "saved #6 | drawer home | loose | kind lesson | supersedes #4, #5\nnames: none of its words is a thing of the map\n",
        "{out:?}"
    );
    assert_eq!(
        states(&sandbox)?,
        "current current current superseded superseded current"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT count(*) FROM memory WHERE owner = 'bo' AND state = 'current'"
        )?,
        "1"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(origin, ' ') FROM (SELECT origin FROM memory WHERE owner = 'bo' AND origin IS NOT NULL ORDER BY id)"
        )?,
        "adopted:ana#3 adopted:ana#1"
    );
    Ok(())
}

// a list that has one memory of another agent and one of yours merges the copy and your own.
#[test]
fn a_list_of_mixed_owners_copies_only_what_is_not_yours() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("bo", "lesson", "Four", "body four")?;
    let out = merge(&sandbox, "bo", &["4", "--merge", "1"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.stdout,
        "saved #6 | drawer home | loose | kind lesson | supersedes #4, #5\nnames: none of its words is a thing of the map\n",
        "{out:?}"
    );
    assert_eq!(
        text(&sandbox, "SELECT state FROM memory WHERE id = 1")?,
        "current"
    );
    Ok(())
}

// when one memory of another agent cannot be merged, the copies of the others are not left behind.
#[test]
fn a_failed_merge_leaves_no_copy_behind() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(merge(&sandbox, "ana", &["1", "--merge", "2"])?.code, 0);
    let out = merge(&sandbox, "bo", &["3", "--merge", "1"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert_eq!(text(&sandbox, "SELECT count(*) FROM memory")?, "4");
    Ok(())
}

// memories that live in different drawers are not merged: the new one would have to choose one drawer.
#[test]
fn memories_of_different_drawers_are_not_merged() -> TestResult {
    let sandbox = ready()?;
    sandbox.add_drawer("docs", "docs")?;
    let saved = sandbox
        .kioku(&[
            "save", "--drawer", "docs", "--kind", "lesson", "--", "Doc", "doc body",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let out = merge(&sandbox, "ana", &["1", "--merge", "4"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("drawer"), "{out:?}");
    assert_eq!(text(&sandbox, "SELECT count(*) FROM memory")?, "4");
    Ok(())
}
