//! "See also" links: two current memories joined without direction, signed by the database and kept.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wk:worker"])?;
    sandbox.save("ana", "lesson", "First", "body one")?;
    sandbox.save("ana", "lesson", "Second", "body two")?;
    Ok(sandbox)
}

fn run(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    sandbox.kioku(args).agent(agent).run()
}

fn text(sandbox: &Sandbox, sql: &str) -> Result<String, Box<dyn Error>> {
    Ok(sandbox
        .raw()?
        .query_row(&format!("SELECT CAST(({sql}) AS TEXT)"), [], |row| {
            row.get(0)
        })?)
}

// a link has no direction and is not repeated; both memories show it in one line.
#[test]
fn a_link_joins_two_memories_without_direction_and_is_not_repeated() -> TestResult {
    let sandbox = ready()?;
    let first = run(&sandbox, "ana", &["link", "2", "1"])?;
    assert_eq!(first.code, 0, "{first:?}");
    assert_eq!(first.stdout, "linked #1 and #2\n");
    assert_eq!(
        text(&sandbox, "SELECT a || ' ' || b || ' ' || agent FROM link")?,
        "1 2 ana"
    );
    let again = run(&sandbox, "bo", &["link", "1", "2"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("already linked"), "{again:?}");
    assert_eq!(text(&sandbox, "SELECT count(*) FROM link")?, "1");
    let one = run(&sandbox, "bo", &["show", "1"])?;
    assert!(one.stdout.contains("see also: #2\n"), "{one:?}");
    let two = run(&sandbox, "bo", &["show", "2"])?;
    assert!(two.stdout.contains("see also: #1\n"), "{two:?}");
    let plain = run(&sandbox, "bo", &["show", "1"])?;
    assert_eq!(plain.stdout.matches("see also").count(), 1);
    assert_eq!(
        text(
            &sandbox,
            "SELECT agent || ' ' || memory || ' ' || detail FROM event WHERE action = 'linked'"
        )?,
        "ana 1 with #2"
    );
    Ok(())
}

// a memory is not linked to itself nor to what does not exist; the answers say what to do.
#[test]
fn a_memory_is_not_linked_to_itself_or_to_what_does_not_exist() -> TestResult {
    let sandbox = ready()?;
    let itself = run(&sandbox, "ana", &["link", "1", "1"])?;
    assert_eq!(itself.code, 1, "{itself:?}");
    assert!(itself.stderr.contains("itself"), "{itself:?}");
    for args in [["link", "1", "99"], ["link", "99", "1"]] {
        let out = run(&sandbox, "ana", &args)?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stderr.contains("#99"), "{out:?}");
        assert!(out.stderr.contains("kioku search"), "{out:?}");
    }
    for args in [
        &["link", "1"][..],
        &["link", "1", "2", "3"],
        &["link", "one", "2"],
    ] {
        assert_eq!(run(&sandbox, "ana", args)?.code, 2, "{args:?}");
    }
    assert_eq!(text(&sandbox, "SELECT count(*) FROM link")?, "0");
    Ok(())
}

// a replaced memory is not linked: the answer says which one counts today.
#[test]
fn a_replaced_memory_is_not_linked_and_the_answer_names_the_one_that_counts() -> TestResult {
    let sandbox = ready()?;
    let replaced = run(
        &sandbox,
        "ana",
        &[
            "supersede",
            "2",
            "--reason",
            "Changed",
            "--",
            "Third",
            "body three",
        ],
    )?;
    assert_eq!(replaced.code, 0, "{replaced:?}");
    let out = run(&sandbox, "ana", &["link", "1", "2"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("#3"), "{out:?}");
    assert_eq!(text(&sandbox, "SELECT count(*) FROM link")?, "0");
    assert_eq!(run(&sandbox, "ana", &["link", "1", "3"])?.code, 0);
    Ok(())
}

// the database signs the link, orders it and does not let it be removed or changed.
#[test]
fn the_database_signs_and_keeps_the_link() -> TestResult {
    let sandbox = ready()?;
    assert_eq!(run(&sandbox, "ana", &["link", "1", "2"])?.code, 0);
    let raw = sandbox.raw()?;
    for (sql, why) in [
        ("DELETE FROM link", "a link cannot be deleted"),
        ("UPDATE link SET agent = 'bo'", "a link cannot be changed"),
        (
            "INSERT INTO link (a, b, agent) VALUES (2, 1, 'ana')",
            "smaller number first",
        ),
        (
            "INSERT INTO link (a, b, agent) VALUES (1, 2, 'bo')",
            "already linked",
        ),
        (
            "INSERT INTO link (a, b, agent) VALUES (1, 1, 'bo')",
            "itself",
        ),
    ] {
        let error = raw
            .execute_batch(sql)
            .err()
            .map_or_default(|e| e.to_string());
        assert!(error.contains(why), "{sql}: {error}");
    }
    let signed: String = raw.query_row("SELECT agent FROM link", [], |row| row.get(0))?;
    assert_eq!(signed, "ana");
    Ok(())
}

// only who sees both memories sees the link, and cannot link to a memory out of sight.
#[test]
fn only_who_sees_both_memories_sees_the_link() -> TestResult {
    let sandbox = ready()?;
    sandbox.add_drawer("docs", "docs")?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tied", "--drawer", "docs"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let saved = sandbox
        .kioku(&[
            "save", "--drawer", "docs", "--kind", "lesson", "--", "In docs", "doc body",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    assert_eq!(run(&sandbox, "ana", &["link", "1", "3"])?.code, 0);
    let seen = run(&sandbox, "ana", &["show", "3"])?;
    assert!(seen.stdout.contains("see also: #1"), "{seen:?}");
    let tied = run(&sandbox, "tied", &["show", "3"])?;
    assert_eq!(tied.code, 0, "{tied:?}");
    assert!(!tied.stdout.contains("see also"), "{tied:?}");
    let out = run(&sandbox, "tied", &["link", "3", "1"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("#1"), "{out:?}");
    Ok(())
}

// a worker only reads and leaves notes.
#[test]
fn a_worker_does_not_link() -> TestResult {
    let sandbox = ready()?;
    let out = run(&sandbox, "wk", &["link", "1", "2"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("worker"), "{out:?}");
    Ok(())
}
