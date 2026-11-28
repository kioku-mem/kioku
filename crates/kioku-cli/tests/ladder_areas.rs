//! The ladder and the areas: the work of a ladder is the highest task above the rung that is not an area, the area is
//! named in one line and none of what is known about it is a decision of the line, an area has no ladder, and an area
//! is never the rung of a session.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use ladder::{ask, decide, decision_numbers, lines, lines_with, open_plain, show};
use sessions::{folder, go, names, rung, said_in};
use tasks::{opened_id, ready, said, snapshot};

/// Opens an area with its short name and returns its id.
fn area(sandbox: &Sandbox, title: &str, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let args = [
        "open",
        "--area",
        title,
        "--name",
        name,
        "--why",
        "What is known about the topic",
    ];
    let out = go(sandbox, Some("ana"), None, &args)?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(opened_id(&out))
}

/// Opens a work under `parent` with a description and returns its id.
fn described(
    sandbox: &Sandbox,
    parent: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let args = [
        "open",
        "--parent",
        parent,
        "--why",
        "Make the invoices clear",
        "--description",
        "Plan in docs/invoices.md",
        "--",
        title,
    ];
    let out = go(sandbox, Some("ana"), None, &args)?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(opened_id(&out))
}

/// The place of the first line that starts with `start`.
fn place(out: &harness::Out, start: &str) -> Option<usize> {
    lines(out).iter().position(|line| line.starts_with(start))
}

// the ladder of a step of a work that hangs from an area stops at the work: the area is named once in a line after the
// description and before the steps, the area is not a mother of steps, and what is decided in the area or in another
// work of the area is not a decision of the line.
#[test]
fn the_ladder_stops_at_the_work_below_its_area() -> TestResult {
    let (sandbox, _) = ready()?;
    let theme = area(&sandbox, "Billing theme", "billing")?;
    let work = described(&sandbox, &theme, "Invoice work")?;
    let first = open_plain(&sandbox, Some(&work), "Step first")?;
    let second = open_plain(&sandbox, Some(&work), "Step second")?;
    let other = open_plain(&sandbox, Some(&theme), "Gate repair")?;
    decide(
        &sandbox,
        &theme,
        "Whole theme ruling",
        "Known for every job of the theme",
    )?;
    decide(
        &sandbox,
        &work,
        "Invoice direction",
        "Bring buyers with clear pages",
    )?;
    decide(&sandbox, &first, "Header pick", "Narrow bar on top")?;
    decide(
        &sandbox,
        &other,
        "Neighbour verdict",
        "Concerns only the neighbour",
    )?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &first])?;
    let out = show(&sandbox, Some("s1"), None)?;
    assert_eq!(
        lines_with(&out, &format!("ladder {first} | work {work} | session")),
        1,
        "{out:?}"
    );
    assert_eq!(
        lines_with(&out, &format!("work {work} | Invoice work | open")),
        1
    );
    let named = format!("area: billing ({theme}) | kioku show {theme}");
    assert_eq!(lines_with(&out, &named), 1, "{out:?}");
    assert_eq!(lines_with(&out, "area:"), 1, "{out:?}");
    let (described, area_line, steps) = (
        place(&out, "  description:"),
        place(&out, "area:"),
        place(&out, "rungs of"),
    );
    assert!(described < area_line && area_line < steps, "{out:?}");
    assert_eq!(
        lines_with(&out, &format!("rungs of {work} | Invoice work:")),
        1
    );
    assert_eq!(
        lines_with(
            &out,
            &format!("  {first} | active | Step first | held by ana <- here")
        ),
        1
    );
    assert_eq!(
        lines_with(&out, &format!("  {second} | open | Step second")),
        1
    );
    for gone in [
        format!("rungs of {theme}"),
        "Gate repair".to_owned(),
        "Billing theme".to_owned(),
        "Whole theme ruling".to_owned(),
        "Neighbour verdict".to_owned(),
    ] {
        assert_eq!(lines_with(&out, &gone), 0, "{gone}: {out:?}");
    }
    assert_eq!(decision_numbers(&out).len(), 2, "{out:?}");
    assert_eq!(lines_with(&out, "Invoice direction"), 1);
    assert_eq!(lines_with(&out, "Header pick"), 1);
    // the other work of the area has its own ladder, with the same area and none of the first work
    let neighbour = show(&sandbox, None, Some(&other))?;
    assert_eq!(lines_with(&neighbour, &named), 1, "{neighbour:?}");
    assert_eq!(lines_with(&neighbour, "Neighbour verdict"), 1);
    assert_eq!(lines_with(&neighbour, "Invoice direction"), 0);
    assert_eq!(lines_with(&neighbour, "Whole theme ruling"), 0);
    Ok(())
}

// the work given in the command is marked, with its area named once and the decisions of its own line only; a work that
// hangs from no area does not carry the line of the area.
#[test]
fn the_work_itself_is_marked_with_its_area_and_a_free_work_has_none() -> TestResult {
    let (sandbox, _) = ready()?;
    let theme = area(&sandbox, "Billing theme", "billing")?;
    let work = described(&sandbox, &theme, "Invoice work")?;
    open_plain(&sandbox, Some(&work), "Step first")?;
    decide(
        &sandbox,
        &theme,
        "Whole theme ruling",
        "Known for every job of the theme",
    )?;
    let out = show(&sandbox, None, Some(&work))?;
    assert_eq!(
        lines_with(&out, &format!("ladder {work} | work {work} | given")),
        1
    );
    assert_eq!(
        lines_with(&out, &format!("work {work} | Invoice work | open <- here")),
        1,
        "{out:?}"
    );
    assert_eq!(
        lines_with(
            &out,
            &format!("area: billing ({theme}) | kioku show {theme}")
        ),
        1
    );
    assert_eq!(lines_with(&out, "Whole theme ruling"), 0);
    assert_eq!(lines_with(&out, "decisions: none"), 1);
    let free = open_plain(&sandbox, None, "Loose work")?;
    let plain = show(&sandbox, None, Some(&free))?;
    assert_eq!(lines_with(&plain, "area:"), 0, "{plain:?}");
    Ok(())
}

// an area is not a ladder: asking for it is refused with code 1, the answer says it is an area and not a step and
// gives the way to `kioku show`, with or without a session, and nothing is written, neither in the database nor in the
// folder of the sessions.
#[test]
fn an_area_has_no_ladder() -> TestResult {
    let (sandbox, _) = ready()?;
    let theme = area(&sandbox, "Billing theme", "billing")?;
    open_plain(&sandbox, Some(&theme), "Invoice work")?;
    let before = (snapshot(&sandbox)?, names(&folder(&sandbox)));
    for session in [None, Some("s9")] {
        let out = ask(&sandbox, "ana", session, Some(&theme))?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert!(out.stderr.contains("area"), "{out:?}");
        assert!(
            out.stderr.contains(&format!("kioku show {theme}")),
            "{out:?}"
        );
        assert!(!out.stderr.contains("Billing theme"), "{out:?}");
    }
    assert_eq!(before, (snapshot(&sandbox)?, names(&folder(&sandbox))));
    Ok(())
}

// a work moved into an area is still a work: it keeps its own steps, the area is named, and moving points the rung of
// the session at it.
#[test]
fn a_work_moved_into_an_area_is_still_a_work() -> TestResult {
    let (sandbox, _) = ready()?;
    let theme = area(&sandbox, "Billing theme", "billing")?;
    let free = open_plain(&sandbox, None, "Loose work")?;
    let step = open_plain(&sandbox, Some(&free), "Loose step")?;
    said_in(
        &sandbox,
        "ana",
        "s2",
        0,
        &[
            "move",
            &free,
            "--to",
            &theme,
            "--reason",
            "It is billing work",
        ],
    )?;
    assert_eq!(rung(&sandbox, "s2")?, free);
    let out = show(&sandbox, Some("s2"), None)?;
    assert_eq!(
        lines_with(&out, &format!("ladder {free} | work {free} | session")),
        1,
        "{out:?}"
    );
    assert_eq!(
        lines_with(&out, &format!("work {free} | Loose work | open <- here")),
        1
    );
    assert_eq!(
        lines_with(
            &out,
            &format!("area: billing ({theme}) | kioku show {theme}")
        ),
        1
    );
    assert_eq!(
        lines_with(&out, &format!("rungs of {free} | Loose work:")),
        1
    );
    assert_eq!(
        lines_with(&out, &format!("  {step} | open | Loose step")),
        1
    );
    assert_eq!(lines_with(&out, &format!("rungs of {theme}")), 0);
    Ok(())
}

// an area is not a rung: saving a memory in an area or leaving it a note does not note it as the rung, the rung stays
// where it was, and a session that only touches an area has no rung.
#[test]
fn touching_an_area_does_not_make_it_the_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let theme = area(&sandbox, "Billing theme", "billing")?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &gate])?;
    assert_eq!(rung(&sandbox, "s1")?, gate);
    let saved = [
        "save",
        "--task",
        &theme,
        "--kind",
        "lesson",
        "--",
        "Billing fact",
        "Known about the theme",
    ];
    said_in(&sandbox, "ana", "s1", 0, &saved)?;
    assert_eq!(rung(&sandbox, "s1")?, gate, "saving in an area");
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["note", &theme, "a word for the theme"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, gate, "a note for an area");
    let own = [
        "save",
        "--task",
        &theme,
        "--kind",
        "lesson",
        "--",
        "Ledger remark",
        "Invoices go out monthly",
    ];
    said_in(&sandbox, "ana", "s2", 0, &own)?;
    said_in(
        &sandbox,
        "ana",
        "s2",
        0,
        &["note", &theme, "another word for it"],
    )?;
    assert_eq!(
        rung(&sandbox, "s2")?,
        "none",
        "a session that only touches an area"
    );
    let out = show(&sandbox, Some("s2"), None)?;
    assert_eq!(
        out.stdout.lines().next(),
        Some("ladder | no rung"),
        "{out:?}"
    );
    said(&sandbox, "ana", 0, &["show", &theme])?;
    Ok(())
}
