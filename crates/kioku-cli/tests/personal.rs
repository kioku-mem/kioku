//! The personal drawer: only the owner and the allowed agents read or write in it, and it comes out of no search
//! that does not ask for it.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, numbers};

/// A house with the owner `pat`, the agents `ana` and `bo`, the worker `wil` and `kai`, who may write in the
/// personal drawer.
fn ready() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    Ok(sandbox)
}

fn private(sandbox: &Sandbox, agent: &str, title: &str, body: &str) -> TestResult {
    let saved = sandbox
        .kioku(&[
            "save", "--drawer", "personal", "--kind", "lesson", "--", title, body,
        ])
        .agent(agent)
        .past_the_door()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    Ok(())
}

fn memories(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(sandbox
        .raw()?
        .query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?)
}

// only the owner and agents with the personal permission read the personal drawer; everyone else is refused.
#[test]
fn only_who_has_the_permission_reads_the_personal_drawer() -> TestResult {
    let sandbox = ready()?;
    private(&sandbox, "pat", "Private plan", "zeta private body")?;
    for reader in ["kai", "pat"] {
        let shown = sandbox.kioku(&["show", "1"]).agent(reader).run()?;
        assert_eq!(shown.code, 0, "{reader} {shown:?}");
        assert!(
            shown.stdout.contains("zeta private body"),
            "{reader} {shown:?}"
        );
        let history = sandbox.kioku(&["history", "1"]).agent(reader).run()?;
        assert_eq!(history.code, 0, "{reader} {history:?}");
        let found = sandbox
            .kioku(&["search", "--drawer", "personal", "zeta"])
            .agent(reader)
            .run()?;
        assert_eq!(numbers(&found), [1], "{reader} {found:?}");
    }
    for reader in ["ana", "bo", "wil"] {
        for args in [
            vec!["show", "1"],
            vec!["history", "1"],
            vec!["search", "--drawer", "personal", "zeta"],
        ] {
            let refused = sandbox.kioku(&args).agent(reader).run()?;
            assert_eq!(refused.code, 1, "{reader} {args:?} {refused:?}");
            assert!(
                refused.stderr.contains("personal") && !refused.all().contains("zeta private body"),
                "{reader} {args:?} {refused:?}"
            );
        }
    }
    Ok(())
}

// who has no permission is refused by every way of writing, the refusal says it is the personal drawer and, when
// saving, the way out, and nothing is left saved.
#[test]
fn who_has_no_permission_writes_nothing_in_the_personal_drawer() -> TestResult {
    let sandbox = ready()?;
    private(&sandbox, "pat", "Private plan", "zeta private body")?;
    private(&sandbox, "kai", "Agent private", "zeta agent body")?;
    sandbox.save("kai", "lesson", "Common note", "pi common body")?;
    let before = memories(&sandbox)?;
    let attempts: [&[&str]; 4] = [
        &[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "T",
            "zeta intruder",
        ],
        &[
            "supersede",
            "2",
            "--reason",
            "No permission",
            "--",
            "Taken",
            "zeta taken",
        ],
        &["adopt", "2"],
        &["link", "3", "2"],
    ];
    for attempt in attempts {
        let refused = sandbox.kioku(attempt).agent("bo").run()?;
        assert_eq!(refused.code, 1, "{attempt:?} {refused:?}");
        assert!(
            refused.stderr.contains("personal"),
            "{attempt:?} {refused:?}"
        );
        assert!(
            attempt.first() != Some(&"save") || refused.stderr.contains("--drawer"),
            "{refused:?}"
        );
    }
    assert_eq!(memories(&sandbox)?, before);
    let links: i64 = sandbox
        .raw()?
        .query_row("SELECT count(*) FROM link", [], |row| row.get(0))?;
    assert_eq!(links, 0);
    Ok(())
}

// who has the permission writes in the personal drawer by saving, replacing, adopting and linking; replacing what
// somebody else wrote leaves the copy and the new memory in the personal drawer.
#[test]
fn who_has_the_permission_writes_in_the_personal_drawer_by_every_way() -> TestResult {
    let sandbox = ready()?;
    private(&sandbox, "pat", "Private plan", "zeta private body")?;
    private(&sandbox, "pat", "Second plan", "zeta second body")?;
    sandbox.save("ana", "lesson", "Common note", "pi common body")?;
    let replaced = sandbox
        .kioku(&[
            "supersede",
            "1",
            "--reason",
            "Updated",
            "--",
            "Private plan v2",
            "zeta new body",
        ])
        .agent("kai")
        .run()?;
    assert_eq!(replaced.code, 0, "{replaced:?}");
    assert!(
        replaced
            .stdout
            .starts_with("saved #5 | drawer personal | loose | kind lesson | supersedes #4"),
        "{replaced:?}"
    );
    let copy: String = sandbox.raw()?.query_row(
        "SELECT drawer || ' ' || origin FROM memory WHERE id = 4",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(copy, "personal adopted:pat#1");
    let adopted = sandbox.kioku(&["adopt", "2"]).agent("kai").run()?;
    assert_eq!(adopted.code, 0, "{adopted:?}");
    assert!(adopted.stdout.contains("drawer personal"), "{adopted:?}");
    let linked = sandbox.kioku(&["link", "3", "2"]).agent("kai").run()?;
    assert_eq!(linked.code, 0, "{linked:?}");
    Ok(())
}

// a common memory joined to a personal one shows nothing of the personal one in a search that does not ask for it,
// and the personal search shows the common one, saying in which drawer it is.
#[test]
fn what_is_one_hop_from_a_common_memory_never_brings_the_personal_drawer() -> TestResult {
    let sandbox = ready()?;
    private(&sandbox, "kai", "Agent private", "zeta agent body")?;
    sandbox.save("kai", "lesson", "Common pi note", "pi common body")?;
    let linked = sandbox.kioku(&["link", "2", "1"]).agent("kai").run()?;
    assert_eq!(linked.code, 0, "{linked:?}");
    for search in [
        vec!["search", "pi", "zeta"],
        vec!["search", "--all", "pi", "zeta"],
    ] {
        let found = sandbox.kioku(&search).agent("bo").run()?;
        assert_eq!(numbers(&found), [2], "{search:?} {found:?}");
        let all = found.all();
        for secret in ["Agent private", "zeta agent body", "#1"] {
            assert!(
                !all.contains(secret),
                "{search:?} leaked {secret}: {found:?}"
            );
        }
    }
    let denied = sandbox
        .kioku(&["search", "--drawer", "personal", "zeta"])
        .agent("bo")
        .run()?;
    assert_eq!(denied.code, 1, "{denied:?}");
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    let personal = sandbox
        .kioku(&["search", "--drawer", "personal", "zeta"])
        .agent("kai")
        .run()?;
    assert_eq!(numbers(&personal), [1], "{personal:?}");
    assert!(
        personal
            .stdout
            .contains("see also #2 (drawer home): Common pi note"),
        "{personal:?}"
    );
    Ok(())
}

// a worker is never given the permission of the personal drawer, and no agent is made.
#[test]
fn a_worker_is_never_allowed_in_the_personal_drawer() -> TestResult {
    let sandbox = ready()?;
    let refused = sandbox
        .kioku(&[
            "admin",
            "agent",
            "add",
            "wal",
            "--kind",
            "worker",
            "--personal",
        ])
        .run()?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(refused.stderr.contains("worker"), "{refused:?}");
    assert!(!refused.stderr.contains("database"), "{refused:?}");
    let listed = sandbox.kioku(&["admin", "agent", "list"]).run()?;
    assert!(!listed.stdout.contains("wal"), "{listed:?}");
    Ok(())
}
