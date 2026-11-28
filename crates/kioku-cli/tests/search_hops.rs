//! What a search shows under each memory: the memory that replaced it and the ones it is linked to, one hop away.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult, numbers};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    Ok(sandbox)
}

fn run(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    sandbox.kioku(args).agent(agent).run()
}

fn ok(sandbox: &Sandbox, agent: &str, args: &[&str]) -> TestResult {
    let out = run(sandbox, agent, args)?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(())
}

// a replaced memory comes without its body, names its replacement and the memory that counts today.
#[test]
fn a_replaced_memory_has_no_body_and_points_at_the_one_that_counts_today() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Zebra first", "OLDBODY about the zebra")?;
    ok(
        &sandbox,
        "ana",
        &[
            "supersede",
            "1",
            "--reason",
            "one",
            "--",
            "Zebra second",
            "MIDBODY about the zebra",
        ],
    )?;
    ok(
        &sandbox,
        "ana",
        &[
            "supersede",
            "2",
            "--reason",
            "two",
            "--",
            "Zebra third",
            "NEWBODY about the zebra",
        ],
    )?;
    let out = run(&sandbox, "bo", &["search", "zebra"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(numbers(&out)[0], 3, "{out:?}");
    assert!(out.stdout.contains("NEWBODY"), "{out:?}");
    assert!(
        !out.stdout.contains("OLDBODY") && !out.stdout.contains("MIDBODY"),
        "{out:?}"
    );
    assert!(
        out.stdout.contains("  superseded by #2: Zebra second\n"),
        "{out:?}"
    );
    assert!(
        out.stdout.contains("  superseded by #3: Zebra third\n"),
        "{out:?}"
    );
    assert_eq!(
        out.stdout
            .matches("  the one that counts today is #3; read it with: kioku show 3\n")
            .count(),
        2,
        "{out:?}"
    );
    Ok(())
}

// under a memory come its links, one hop and no more; the lines do not start with a number sign.
#[test]
fn under_a_memory_come_the_memories_one_hop_away_and_no_more() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Alpha", "alphaword body")?;
    sandbox.save("ana", "lesson", "Beta", "betaword body")?;
    sandbox.save("ana", "lesson", "Gamma", "gammaword body")?;
    ok(&sandbox, "ana", &["link", "1", "2"])?;
    ok(&sandbox, "bo", &["link", "2", "3"])?;
    let out = run(&sandbox, "bo", &["search", "alphaword"])?;
    assert!(out.stdout.contains("  see also #2: Beta\n"), "{out:?}");
    assert!(!out.stdout.contains("#3"), "{out:?}");
    assert_eq!(numbers(&out), [1], "{out:?}");
    let middle = run(&sandbox, "bo", &["search", "betaword"])?;
    assert!(
        middle.stdout.contains("  see also #1: Alpha\n"),
        "{middle:?}"
    );
    assert!(
        middle.stdout.contains("  see also #3: Gamma\n"),
        "{middle:?}"
    );
    Ok(())
}

// at most five hops are shown; a line says how many more and how to see them.
#[test]
fn more_than_five_hops_are_cut_with_the_way_to_see_the_rest() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Hub", "centerword body")?;
    for n in 2..=8 {
        sandbox.save("ana", "lesson", &format!("Spoke {n}"), "spoke body")?;
        ok(&sandbox, "ana", &["link", "1", &n.to_string()])?;
    }
    let out = run(&sandbox, "ana", &["search", "centerword"])?;
    assert_eq!(out.stdout.matches("  see also #").count(), 5, "{out:?}");
    assert!(
        out.stdout
            .contains("  and 2 more; see them with: kioku show 1\n"),
        "{out:?}"
    );
    ok(&sandbox, "ana", &["link", "2", "3"])?;
    let seven = run(&sandbox, "ana", &["search", "centerword"])?;
    assert_eq!(seven.stdout.matches("  see also #").count(), 5, "{seven:?}");
    Ok(())
}

// a replaced memory shows its replacement first and then its links.
#[test]
fn a_replaced_memory_shows_its_replacement_and_then_its_links() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Left", "leftword body")?;
    sandbox.save("ana", "lesson", "Right", "rightword body")?;
    ok(&sandbox, "ana", &["link", "1", "2"])?;
    ok(
        &sandbox,
        "ana",
        &[
            "supersede",
            "1",
            "--reason",
            "x",
            "--",
            "Left again",
            "again body",
        ],
    )?;
    let out = run(&sandbox, "ana", &["search", "leftword"])?;
    let replaced = out.stdout.find("  superseded by #3").unwrap_or(usize::MAX);
    let linked = out.stdout.find("  see also #2: Right").unwrap_or(0);
    assert!(replaced < linked, "{out:?}");
    assert!(out.stdout.contains("kioku show 3"), "{out:?}");
    assert!(!out.stdout.contains("leftword body"), "{out:?}");
    Ok(())
}

// a memory with no hops is shown as it always was.
#[test]
fn a_memory_with_no_hops_shows_no_extra_line() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Plain", "plainword body")?;
    let out = run(&sandbox, "ana", &["search", "plainword"])?;
    assert_eq!(
        out.stdout,
        format!(
            "search for \"plainword\" in drawer home; use --all to search every drawer\n#1 | lesson | yours | {} | drawer home | Plain\n> plainword body\n",
            out.stdout.split(" | ").nth(3).unwrap_or_default()
        )
    );
    Ok(())
}

// a hop to a memory the agent cannot see is not shown and not counted.
#[test]
fn a_hop_out_of_sight_is_not_shown() -> TestResult {
    let sandbox = ready()?;
    sandbox.add_drawer("docs", "docs")?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tied", "--drawer", "docs"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    sandbox.save("ana", "lesson", "Home note", "homeword body")?;
    ok(
        &sandbox,
        "ana",
        &[
            "save",
            "--drawer",
            "docs",
            "--kind",
            "lesson",
            "--",
            "Docs note",
            "docword body",
        ],
    )?;
    ok(&sandbox, "ana", &["link", "1", "2"])?;
    let seen = run(&sandbox, "tied", &["search", "--drawer", "docs", "docword"])?;
    assert_eq!(numbers(&seen), [2], "{seen:?}");
    assert!(!seen.stdout.contains("see also"), "{seen:?}");
    let owner = run(&sandbox, "ana", &["search", "--drawer", "docs", "docword"])?;
    assert!(
        owner
            .stdout
            .contains("  see also #1 (drawer home): Home note\n"),
        "{owner:?}"
    );
    Ok(())
}
