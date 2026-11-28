//! `kioku review` and what texts cite: task ids and memory numbers that do not exist, where each one is cited, the
//! task that looks like it and the way to put it right. Only the texts that are alive are looked at.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use looks::{memory, read, section, task};
use tasks::{count, ready, said};

const SUPERSEDE: &str = "kioku supersede";

/// An id like `id` that no task has: the last letter changed.
fn wrong(sandbox: &Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    let (head, last) = id.split_at(id.len().saturating_sub(1));
    let bad = format!("{head}{}", if last == "x" { "y" } else { "x" });
    assert_eq!(
        count(
            sandbox,
            &format!("SELECT count(*) FROM task WHERE id = '{bad}'")
        )?,
        0
    );
    Ok(bad)
}

fn fix(owner_is_caller: bool, number: i64) -> String {
    if owner_is_caller {
        format!("{SUPERSEDE} {number} --reason <why> -- <title> <text>")
    } else {
        format!(
            "kioku adopt {number}, then replace your copy: {SUPERSEDE} <copy> --reason <why> -- <title> <text>"
        )
    }
}

struct World {
    m0: i64,
    a: String,
    bad: String,
    b: String,
    bad2: String,
    m1: i64,
    m2: i64,
    t1: String,
}

fn world(sandbox: &Sandbox) -> Result<World, Box<dyn std::error::Error>> {
    let m0 = memory(
        sandbox,
        "ana",
        "",
        "Anchor point",
        "The anchor is stored in the loft",
    )?;
    let a = task(sandbox, "ana", "", "", "Format the report")?;
    let b = task(sandbox, "ana", "", "", "Print the labels")?;
    let bad = wrong(sandbox, &a)?;
    let bad2 = wrong(sandbox, &b)?;
    let m1 = memory(
        sandbox,
        "ana",
        "",
        "Report notes",
        &format!(
            "see {bad} and {a} and again {bad}, also memory #999999 and #{m0}; ahome-zzzz and home-zzzzz are not ids"
        ),
    )?;
    let m2 = memory(
        sandbox,
        "bo",
        "",
        "Label notes",
        &format!("the plan is in {bad2}"),
    )?;
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            &format!("the layout is in {bad}"),
            "--description",
            "see also #888888",
            "--",
            "Review layout rules",
        ],
    )?;
    let t1 = tasks::opened_id(&out);
    said(sandbox, "ana", 0, &["take", &t1])?;
    said(
        sandbox,
        "ana",
        0,
        &["note", &t1, &format!("moved to {bad}")],
    )?;
    said(
        sandbox,
        "ana",
        0,
        &["park", &t1, "--note", &format!("waiting on {bad}")],
    )?;
    let old = said(
        sandbox,
        "ana",
        0,
        &["open", "--why", &format!("see {bad}"), "--", "Old chore"],
    )?;
    let t2 = tasks::opened_id(&old);
    said(
        sandbox,
        "ana",
        0,
        &["close", &t2, "--abandoned", "--reason", "Not needed"],
    )?;
    let s1 = memory(sandbox, "ana", "", "Old cite", &format!("cites {bad}"))?;
    said(
        sandbox,
        "ana",
        0,
        &[
            "supersede",
            &s1.to_string(),
            "--reason",
            "Clean",
            "--",
            "New cite",
            "Nothing to cite here",
        ],
    )?;
    Ok(World {
        m0,
        a,
        bad,
        b,
        bad2,
        m1,
        m2,
        t1,
    })
}

// what is cited and is not there comes one line for each text, where it is cited, the task it looks like for an id,
// and the way to fix it: a memory of the caller is replaced, one of another agent is adopted first, a task takes a
// note. A memory that was replaced, a closed task, a number that exists and words that only look like ids are not
// looked at.
#[test]
fn what_is_cited_and_does_not_exist_comes_with_where_and_how_to_fix_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let w = world(&sandbox)?;
    let (bad, a, t1) = (&w.bad, &w.a, &w.t1);
    let out = read(&sandbox, "ana", 0, &["review"])?;
    assert!(
        out.stdout
            .contains("\nids and numbers that do not exist (7):\n"),
        "{out:?}"
    );
    let bad2 = section(&out, "ids and numbers that do not exist");
    let note =
        format!("{bad} in a note of {t1} does not exist; maybe {a}? | fix: kioku note {t1} <text>");
    assert_eq!(
        bad2,
        [
            format!(
                "{bad} in #{} does not exist; maybe {a}? | fix: {}",
                w.m1,
                fix(true, w.m1)
            ),
            format!(
                "#999999 in #{} does not exist | fix: {}",
                w.m1,
                fix(true, w.m1)
            ),
            format!(
                "{} in #{} does not exist; maybe {}? | fix: {}",
                w.bad2,
                w.m2,
                w.b,
                fix(false, w.m2)
            ),
            format!(
                "{bad} in the why of {t1} does not exist; maybe {a}? | fix: kioku note {t1} <text>"
            ),
            format!(
                "#888888 in the description of {t1} does not exist | fix: kioku note {t1} <text>"
            ),
            note.clone(),
            note,
        ]
    );
    assert!(!out.stdout.contains(&format!("#{}\n", w.m0)), "{out:?}");
    Ok(())
}

// the other agent sees the same lines with the ways turned round, and the limit cuts them and says how many more.
#[test]
fn the_ways_follow_who_asks_and_the_limit_cuts_the_lines() -> TestResult {
    let (sandbox, _) = ready()?;
    let w = world(&sandbox)?;
    let theirs = read(&sandbox, "bo", 0, &["review"])?;
    let lines = section(&theirs, "ids and numbers that do not exist");
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with(&format!("{} in #{} ", w.bad, w.m1))
                && l.ends_with(&fix(false, w.m1))),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains(&format!(" in #{} ", w.m2)) && l.ends_with(&fix(true, w.m2))),
        "{lines:?}"
    );
    let cut = read(&sandbox, "ana", 0, &["review", "--limit", "3"])?;
    assert_eq!(
        section(&cut, "ids and numbers that do not exist").len(),
        4,
        "{cut:?}"
    );
    assert!(
        cut.stdout
            .lines()
            .any(|l| l == "  and 4 more: kioku review --limit 7"),
        "{cut:?}"
    );
    Ok(())
}

// the task that looks like a missing id is taken only from the drawers that are looked at, and never from the
// personal drawer when it is not asked for.
#[test]
fn the_task_that_looks_like_it_is_never_taken_from_a_drawer_that_was_not_asked_for() -> TestResult {
    let (sandbox, _) = ready()?;
    let pt = task(&sandbox, "kai", "personal", "", "Plan the trip")?;
    let bad = wrong(&sandbox, &pt)?;
    let m3 = memory(&sandbox, "kai", "", "Trip memo", &format!("see {bad}"))?;
    let home = read(&sandbox, "kai", 0, &["review"])?;
    assert!(
        section(&home, "ids and numbers that do not exist").contains(&format!(
            "{bad} in #{m3} does not exist | fix: {}",
            fix(true, m3)
        )),
        "{home:?}"
    );
    assert!(!home.stdout.contains(&pt), "{home:?}");
    let m4 = memory(
        &sandbox,
        "kai",
        "personal",
        "Trip note",
        &format!("see {bad}"),
    )?;
    let personal = read(&sandbox, "kai", 0, &["review", "--drawer", "personal"])?;
    assert!(
        section(&personal, "ids and numbers that do not exist").contains(&format!(
            "{bad} in #{m4} does not exist; maybe {pt}? | fix: {}",
            fix(true, m4)
        )),
        "{personal:?}"
    );
    Ok(())
}

// a text that a person wrote is data: a line break in a title does not start a line of its own.
#[test]
fn a_title_with_a_line_break_does_not_start_another_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = task(&sandbox, "ana", "", "", "Format the report")?;
    let bad = wrong(&sandbox, &a)?;
    memory(
        &sandbox,
        "ana",
        "",
        "Cite\nfake | line",
        &format!("see {bad}"),
    )?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    assert!(
        !out.stdout.lines().any(|l| l.starts_with("fake")),
        "{out:?}"
    );
    assert_eq!(
        section(&out, "ids and numbers that do not exist").len(),
        1,
        "{out:?}"
    );
    Ok(())
}
