//! `kioku health`: one line that says whether the memory works, after trying to write and to search without
//! leaving a trace.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};

/// A house with the owner `pat`, the agents `ana` and `bo`, the worker `wil`, three memories (the first one
/// replaced) and one jot.
fn ready() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;
    sandbox.save("ana", "lesson", "One", "body one")?;
    sandbox.save("ana", "lesson", "Two", "body two")?;
    let replaced = sandbox
        .kioku(&[
            "supersede",
            "1",
            "--reason",
            "Changed",
            "--",
            "One, fixed",
            "body one fixed",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(replaced.code, 0, "{replaced:?}");
    let jotted = sandbox.kioku(&["jot", "a jot"]).agent("wil").run()?;
    assert_eq!(jotted.code, 0, "{jotted:?}");
    Ok(sandbox)
}

/// Everything a probe could leave: rows, events, indexes and the numbers already spent.
fn trace(sandbox: &Sandbox) -> Result<String, Box<dyn std::error::Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT (SELECT count(*) FROM memory) || ' ' || (SELECT count(*) FROM event) || ' ' || (SELECT count(*) FROM jot) \
         || ' ' || (SELECT count(*) FROM memory_fts) || ' ' || (SELECT count(*) FROM jot_fts) \
         || ' ' || (SELECT group_concat(name || '=' || seq, ',') FROM (SELECT name, seq FROM sqlite_sequence ORDER BY name))",
        [],
        |row| row.get(0),
    )?)
}

fn one_line(out: &Out) -> bool {
    out.stdout.lines().count() == 1 && out.stderr.is_empty()
}

// a house that works says so in one line with its counts, and the probe leaves nothing: no row, no event, no number.
#[test]
fn health_says_ok_in_one_line_and_leaves_no_trace() -> TestResult {
    let sandbox = ready()?;
    let before = trace(&sandbox)?;
    for _ in 0..2 {
        let health = sandbox.kioku(&["health"]).agent("bo").run()?;
        assert_eq!(health.code, 0, "{health:?}");
        assert_eq!(
            health.stdout, "kioku ok | memories 3 | current 2 | jots 1\n",
            "{health:?}"
        );
        assert!(one_line(&health), "{health:?}");
        assert_eq!(trace(&sandbox)?, before);
    }
    sandbox.save("ana", "lesson", "Four", "body four")?;
    let next = sandbox.kioku(&["health"]).agent("bo").run()?;
    assert_eq!(
        next.stdout, "kioku ok | memories 4 | current 3 | jots 1\n",
        "{next:?}"
    );
    let saved: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM memory", [], |r| r.get(0))?;
    assert_eq!(saved, 4);
    Ok(())
}

// a worker only reads, and that is not a failure.
#[test]
fn a_worker_only_reads_and_that_is_not_a_failure() -> TestResult {
    let sandbox = ready()?;
    let before = trace(&sandbox)?;
    let health = sandbox.kioku(&["health"]).agent("wil").run()?;
    assert_eq!(health.code, 0, "{health:?}");
    assert_eq!(
        health.stdout, "kioku ok | read only | memories 3 | current 2 | jots 1\n",
        "{health:?}"
    );
    assert_eq!(trace(&sandbox)?, before);
    Ok(())
}

// a tied agent counts and probes only what is its own.
#[test]
fn a_tied_agent_counts_only_its_drawers() -> TestResult {
    let sandbox = ready()?;
    let app = sandbox.add_drawer("app", "projects/app")?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let saved = sandbox
        .kioku(&["save", "--kind", "lesson", "App note", "app body"])
        .agent("tia")
        .dir(&app)
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let health = sandbox.kioku(&["health"]).agent("tia").run()?;
    assert_eq!(
        health.stdout, "kioku ok | memories 1 | current 1 | jots 0\n",
        "{health:?}"
    );
    Ok(())
}

// another writer that holds the turn for too long makes the write fail, in one line and with its status.
#[test]
fn a_writer_that_holds_the_turn_makes_health_fail_to_write() -> TestResult {
    let sandbox = ready()?;
    let holder = sandbox.raw()?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    let health = sandbox.kioku(&["health"]).agent("bo").run()?;
    assert_eq!(health.code, 1, "{health:?}");
    assert!(
        health.stdout.starts_with("kioku fails | write | "),
        "{health:?}"
    );
    assert!(one_line(&health), "{health:?}");
    assert!(!health.all().contains("locked"), "{health:?}");
    holder.execute_batch("ROLLBACK")?;
    let after = sandbox.kioku(&["health"]).agent("bo").run()?;
    assert_eq!(after.code, 0, "{after:?}");
    Ok(())
}

// an index that is not kept makes health fail to search, and the probe is undone all the same; a history that is
// gone makes it fail to write.
#[test]
fn health_fails_when_it_cannot_search_or_cannot_write_and_leaves_nothing() -> TestResult {
    let sandbox = ready()?;
    let before = trace(&sandbox)?;
    sandbox.raw()?.execute_batch("DROP TRIGGER memory_index")?;
    let search = sandbox.kioku(&["health"]).agent("bo").run()?;
    assert_eq!(search.code, 1, "{search:?}");
    assert!(
        search.stdout.starts_with("kioku fails | search | "),
        "{search:?}"
    );
    assert!(one_line(&search), "{search:?}");
    assert_eq!(trace(&sandbox)?, before);
    sandbox.raw()?.execute_batch("DROP TABLE event")?;
    let write = sandbox.kioku(&["health"]).agent("bo").run()?;
    assert_eq!(write.code, 1, "{write:?}");
    assert!(
        write.stdout.starts_with("kioku fails | write | "),
        "{write:?}"
    );
    assert!(one_line(&write), "{write:?}");
    Ok(())
}

// the index of the tasks is part of searching: when it is gone health says it cannot search, in one line, and
// the probe leaves nothing.
#[test]
fn health_fails_when_the_index_of_tasks_is_gone() -> TestResult {
    let sandbox = ready()?;
    sandbox.raw()?.execute_batch("DROP TABLE task_fts")?;
    let reader = sandbox.kioku(&["health"]).agent("wil").run()?;
    assert_eq!(reader.code, 1, "{reader:?}");
    assert!(
        reader.stdout.starts_with("kioku fails | search | "),
        "{reader:?}"
    );
    assert!(one_line(&reader), "{reader:?}");
    let writer = sandbox.kioku(&["health"]).agent("bo").run()?;
    assert_eq!(writer.code, 1, "{writer:?}");
    assert!(one_line(&writer), "{writer:?}");
    Ok(())
}

// with no house, or a file that is not a database, the memory does not answer: status 3 and one line.
#[test]
fn health_says_when_the_memory_does_not_answer() -> TestResult {
    let sandbox = Sandbox::new()?;
    let nowhere = sandbox
        .kioku(&["health"])
        .agent("bo")
        .home_var(&sandbox.outside().display().to_string())
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(nowhere.code, 3, "{nowhere:?}");
    assert!(
        nowhere.stdout.starts_with("kioku unreachable | "),
        "{nowhere:?}"
    );
    assert!(one_line(&nowhere), "{nowhere:?}");
    let broken = sandbox.root().join("broken");
    std::fs::create_dir_all(broken.join(".kioku"))?;
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database",
    )?;
    let damaged = sandbox
        .kioku(&["health"])
        .agent("bo")
        .home_var(&broken.display().to_string())
        .dir(&broken)
        .run()?;
    assert_eq!(damaged.code, 3, "{damaged:?}");
    assert!(
        damaged.stdout.starts_with("kioku unreachable | "),
        "{damaged:?}"
    );
    assert!(one_line(&damaged), "{damaged:?}");
    Ok(())
}

// who calls must be said, and a caller the house does not know is a failure with its own word.
#[test]
fn health_needs_a_caller_the_house_knows() -> TestResult {
    let sandbox = ready()?;
    let nobody = sandbox.kioku(&["health"]).run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    let stranger = sandbox.kioku(&["health"]).agent("zed").run()?;
    assert_eq!(stranger.code, 1, "{stranger:?}");
    assert!(
        stranger.stdout.starts_with("kioku fails | agent | "),
        "{stranger:?}"
    );
    let extra = sandbox.kioku(&["health", "now"]).agent("bo").run()?;
    assert_eq!(extra.code, 2, "{extra:?}");
    Ok(())
}

// several at once while somebody saves: none of them fails, none disturbs the saves, and none leaves anything.
#[test]
fn several_health_checks_at_once_with_somebody_saving_do_not_trip_over_each_other() -> TestResult {
    let sandbox = ready()?;
    let checks = std::thread::scope(
        |scope| -> Result<Vec<Out>, Box<dyn std::error::Error + Send + Sync>> {
            let runners: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| -> Result<Vec<Out>, String> {
                        (0..5)
                            .map(|_| {
                                sandbox
                                    .kioku(&["health"])
                                    .agent("bo")
                                    .run()
                                    .map_err(|e| e.to_string())
                            })
                            .collect()
                    })
                })
                .collect();
            for n in 0..20 {
                let saved = sandbox
                    .kioku(&[
                        "save",
                        "--kind",
                        "lesson",
                        &format!("Busy {n}"),
                        &format!("busy body {n}"),
                    ])
                    .agent("ana")
                    .run()
                    .map_err(|e| e.to_string())?;
                assert_eq!(saved.code, 0, "{saved:?}");
            }
            let mut all = Vec::new();
            for runner in runners {
                let done = runner
                    .join()
                    .map_err(|_| "a health runner panicked".to_owned())??;
                all.extend(done);
            }
            Ok(all)
        },
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(checks.len(), 20);
    for check in &checks {
        assert_eq!(check.code, 0, "{check:?}");
        assert!(
            check.stdout.starts_with("kioku ok | memories "),
            "{check:?}"
        );
    }
    let (count, top, indexed): (i64, i64, i64) = sandbox.raw()?.query_row(
        "SELECT count(*), max(id), (SELECT count(*) FROM memory_fts) + (SELECT count(*) FROM memory_superseded_fts) FROM memory",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!((count, top, indexed), (23, 23, 23));
    Ok(())
}
