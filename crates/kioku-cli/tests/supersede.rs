//! Replacing a memory with another: what is kept, what is refused and how the answer reads.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wk:worker"])?;
    Ok(sandbox)
}

fn replace(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut all = vec!["supersede"];
    all.extend_from_slice(args);
    sandbox.kioku(&all).agent(agent).run()
}

fn count(sandbox: &Sandbox, sql: &str) -> Result<i64, Box<dyn Error>> {
    Ok(sandbox.raw()?.query_row(sql, [], |row| row.get(0))?)
}

fn text(sandbox: &Sandbox, sql: &str) -> Result<String, Box<dyn Error>> {
    Ok(sandbox.raw()?.query_row(sql, [], |row| row.get(0))?)
}

// the old memory stays whole and is marked, the new one is current, in the same drawer and type, and the line says so.
#[test]
fn replacing_leaves_the_old_memory_whole_and_marked() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Old title", "old body alpha")?;
    let out = replace(
        &sandbox,
        "ana",
        &[
            "1",
            "--reason",
            "It changed in spring",
            "--",
            "New title",
            "new body alpha",
        ],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.stdout,
        "saved #2 | drawer home | loose | kind lesson | supersedes #1\nnames: none of its words is a thing of home\n"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT state || ' ' || title || ' ' || body FROM memory WHERE id = 1"
        )?,
        "superseded Old title old body alpha"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT state || ' ' || owner || ' ' || kind || ' ' || drawer || ' ' || title FROM memory WHERE id = 2"
        )?,
        "current ana lesson home New title"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT old || ' ' || new || ' ' || agent || ' ' || reason FROM supersession"
        )?,
        "1 2 ana It changed in spring"
    );
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM event WHERE action = 'superseded' AND memory = 1"
        )?,
        1
    );
    Ok(())
}

// the new memory is born in the drawer of the old one with its type; --kind changes the type.
#[test]
fn the_new_memory_takes_the_drawer_and_type_of_the_old_one_unless_told_otherwise() -> TestResult {
    let sandbox = ready()?;
    sandbox.add_drawer("docs", "docs")?;
    let saved = sandbox
        .kioku(&[
            "save",
            "--drawer",
            "docs",
            "--kind",
            "knowledge",
            "--",
            "Doc fact",
            "A fact",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let same = replace(
        &sandbox,
        "ana",
        &[
            "1",
            "--reason",
            "Reworded",
            "--",
            "Doc fact 2",
            "A better fact",
        ],
    )?;
    assert_eq!(
        same.stdout,
        "saved #2 | drawer docs | loose | kind knowledge | supersedes #1\nnames: none of its words is a thing of docs or of home\n",
        "{same:?}"
    );
    let other = replace(
        &sandbox,
        "ana",
        &[
            "2",
            "--kind",
            "decision",
            "--reason",
            "It is a decision",
            "--",
            "Doc decision",
            "We decided",
        ],
    )?;
    assert_eq!(
        other.stdout,
        "saved #3 | drawer docs | loose | kind decision | supersedes #2\nnames: none of its words is a thing of docs or of home\n",
        "{other:?}"
    );
    Ok(())
}

// without a reason the command is badly written; so is a type that does not exist or a number that is not one.
#[test]
fn a_reason_is_required_and_the_rest_of_the_line_is_checked() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Old", "old body")?;
    let none = replace(&sandbox, "ana", &["1", "--", "New", "new body"])?;
    assert_eq!(none.code, 2, "{none:?}");
    assert!(none.stderr.contains("--reason"), "{none:?}");
    let blank = replace(
        &sandbox,
        "ana",
        &["1", "--reason", "   ", "--", "New", "new body"],
    )?;
    assert_eq!(blank.code, 2, "{blank:?}");
    let kind = replace(
        &sandbox,
        "ana",
        &[
            "1", "--kind", "poem", "--reason", "x", "--", "New", "new body",
        ],
    )?;
    assert_eq!(kind.code, 2, "{kind:?}");
    assert!(kind.stderr.contains("decision"), "{kind:?}");
    let word = replace(
        &sandbox,
        "ana",
        &["one", "--reason", "x", "--", "New", "new body"],
    )?;
    assert_eq!(word.code, 2, "{word:?}");
    let date = replace(
        &sandbox,
        "ana",
        &[
            "1",
            "--date",
            "2000-01-01",
            "--reason",
            "x",
            "--",
            "New",
            "new body",
        ],
    )?;
    assert_eq!(date.code, 2, "{date:?}");
    let twice = replace(
        &sandbox,
        "ana",
        &[
            "1", "--reason", "a", "--reason", "b", "--", "New", "new body",
        ],
    )?;
    assert_eq!(twice.code, 2, "{twice:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 1);
    Ok(())
}

// what is already replaced is not replaced again: the answer names the memory that counts today.
#[test]
fn a_replaced_memory_is_not_replaced_again_and_the_answer_names_the_one_that_counts() -> TestResult
{
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Old", "old body")?;
    replace(
        &sandbox,
        "ana",
        &["1", "--reason", "one", "--", "Second", "second body"],
    )?;
    replace(
        &sandbox,
        "ana",
        &["2", "--reason", "two", "--", "Third", "third body"],
    )?;
    let again = replace(
        &sandbox,
        "ana",
        &["1", "--reason", "three", "--", "Fourth", "fourth body"],
    )?;
    assert_eq!(again.code, 1, "{again:?}");
    assert!(again.stderr.contains("#3"), "{again:?}");
    assert!(again.stderr.contains("superseded"), "{again:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 3);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM supersession")?, 2);
    Ok(())
}

// a number that is not there points at search; nothing is saved.
#[test]
fn a_number_that_does_not_exist_points_at_search() -> TestResult {
    let sandbox = ready()?;
    let out = replace(&sandbox, "ana", &["99", "--reason", "x", "--", "T", "B"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("kioku search"), "{out:?}");
    assert!(out.stderr.contains("#99"), "{out:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 0);
    Ok(())
}

// the date of a supersession is the database's, not the caller's.
#[test]
fn the_date_of_a_replacement_is_the_time_it_happened() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Old", "old body")?;
    replace(
        &sandbox,
        "ana",
        &["1", "--reason", "now", "--", "New", "new body"],
    )?;
    let recent = count(
        &sandbox,
        "SELECT (julianday('now') - julianday(at)) * 86400 < 60 FROM supersession",
    )?;
    assert_eq!(recent, 1);
    Ok(())
}

// the new body can come from the standard input; text is data and the reason is shown escaped.
#[test]
fn the_body_can_come_from_the_standard_input() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Old", "old body")?;
    let out = sandbox
        .kioku(&["supersede", "1", "--reason", "Piped", "--", "New", "-"])
        .agent("ana")
        .stdin(b"first line\nsecond line\n")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        text(&sandbox, "SELECT body FROM memory WHERE id = 2")?,
        "first line\nsecond line\n"
    );
    Ok(())
}

// a worker only reads and leaves notes.
#[test]
fn a_worker_does_not_replace() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Old", "old body")?;
    let out = replace(
        &sandbox,
        "wk",
        &["1", "--reason", "x", "--", "New", "new body"],
    )?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("worker"), "{out:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 1);
    Ok(())
}

// several agents replacing the same memory at the same moment: one wins, the others are refused, nothing is half done.
#[test]
fn replacing_the_same_memory_at_the_same_time_leaves_exactly_one_winner() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Contested", "contested body")?;
    let codes: Vec<i32> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..6)
            .map(|n| {
                let sandbox = &sandbox;
                scope.spawn(move || {
                    let title = format!("Winner {n}");
                    sandbox
                        .kioku(&["supersede", "1", "--reason", "race", "--", &title, "body"])
                        .agent("ana")
                        .run()
                        .map_or(-1, |out| out.code)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or(-1))
            .collect()
    });
    assert_eq!(
        codes.iter().filter(|code| **code == 0).count(),
        1,
        "{codes:?}"
    );
    assert_eq!(
        codes.iter().filter(|code| **code == 1).count(),
        5,
        "{codes:?}"
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM supersession")?, 1);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 2);
    Ok(())
}
