//! The ladder after moving a task: the task hangs from its new mother, its work and its brothers are the ones of the
//! new mother and the decisions of the old work are no longer of its line; a child of a drawer the caller does not see
//! is neither shown nor counted; and moving points the rung of the session at the task that moved.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ladder::{ask, decide, lines_with, open_plain, save_kind, show};
use sessions::{rung, said_in};
use tasks::{ready, said};

fn relocate(sandbox: &harness::Sandbox, task: &str, to: &str) -> TestResult {
    said(
        sandbox,
        "ana",
        0,
        &["move", task, "--to", to, "--reason", "It belongs there"],
    )?;
    Ok(())
}

// a moved task is shown hanging from its new mother: its work is the work above the new mother, its brothers are the
// children of the new mother and not of the old one, and what was decided in the old work is no longer in its line.
#[test]
fn a_moved_task_is_shown_in_its_new_mother() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open_plain(&sandbox, None, "Roof work")?;
    let tiles = open_plain(&sandbox, Some(&roof), "Fit the tiles")?;
    let gutter = open_plain(&sandbox, Some(&roof), "Seal the gutter")?;
    let wall = open_plain(&sandbox, None, "Wall work")?;
    let bricks = open_plain(&sandbox, Some(&wall), "Paint the bricks")?;
    decide(&sandbox, &roof, "Tiles verdict", "Slate stays up top")?;
    decide(&sandbox, &wall, "Brick plan", "Lime mortar for joints")?;
    let before = show(&sandbox, None, Some(&tiles))?;
    assert_eq!(
        lines_with(&before, &format!("ladder {tiles} | work {roof} | given")),
        1
    );
    assert_eq!(
        lines_with(&before, &format!("  {gutter} | open | Seal the gutter")),
        1
    );
    relocate(&sandbox, &tiles, &wall)?;
    let out = show(&sandbox, None, Some(&tiles))?;
    assert_eq!(
        lines_with(&out, &format!("ladder {tiles} | work {wall} | given")),
        1,
        "{out:?}"
    );
    assert_eq!(
        lines_with(&out, &format!("rungs of {wall} | Wall work:")),
        1
    );
    assert_eq!(
        lines_with(&out, &format!("  {tiles} | open | Fit the tiles <- here")),
        1
    );
    assert_eq!(
        lines_with(&out, &format!("  {bricks} | open | Paint the bricks")),
        1
    );
    for gone in ["Seal the gutter", "Roof work", "Tiles verdict"] {
        assert_eq!(lines_with(&out, gone), 0, "{gone}: {out:?}");
    }
    assert_eq!(lines_with(&out, "Brick plan"), 1);
    // the one that stayed no longer sees the moved one among its brothers
    let stayed = show(&sandbox, None, Some(&gutter))?;
    assert_eq!(
        lines_with(&stayed, &format!("rungs of {roof} | Roof work:")),
        1
    );
    assert_eq!(lines_with(&stayed, "Fit the tiles"), 0);
    assert_eq!(lines_with(&stayed, "Tiles verdict"), 1);
    // hung lower, the work is the same and the brothers are the ones of the new mother
    relocate(&sandbox, &tiles, &bricks)?;
    let lower = show(&sandbox, None, Some(&tiles))?;
    assert_eq!(
        lines_with(&lower, &format!("ladder {tiles} | work {wall} | given")),
        1
    );
    assert_eq!(
        lines_with(&lower, &format!("rungs of {bricks} | Paint the bricks:")),
        1
    );
    assert_eq!(lines_with(&lower, &format!("rungs of {wall}")), 0);
    // a whole work hung from another stops being a work: its steps go up to the new work
    let floor = open_plain(&sandbox, None, "Floor work")?;
    let planks = open_plain(&sandbox, Some(&floor), "Lay the planks")?;
    relocate(&sandbox, &floor, &wall)?;
    let moved = show(&sandbox, None, Some(&planks))?;
    assert_eq!(
        lines_with(&moved, &format!("ladder {planks} | work {wall} | given")),
        1
    );
    assert_eq!(
        lines_with(&moved, &format!("rungs of {floor} | Floor work:")),
        1
    );
    assert_eq!(
        lines_with(
            &moved,
            &format!("  {planks} | open | Lay the planks <- here")
        ),
        1
    );
    Ok(())
}

// a child of a drawer that the caller does not see, hung from a mother of a drawer that it sees, is not shown and not
// counted: neither it, nor its decision, nor its title, nor the count of its other memories; who sees both drawers sees
// it.
#[test]
fn a_child_of_a_drawer_that_is_not_seen_is_not_shown_nor_counted() -> TestResult {
    let (sandbox, app) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let made = sandbox
        .kioku(&["open", "--why", "Because it is needed", "--", "App work"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let mother = tasks::opened_id(&made);
    let child = open_plain(&sandbox, None, "Home step")?;
    let verdict = decide(
        &sandbox,
        &child,
        "Hidden home verdict",
        "Never shown to the app agent",
    )?;
    save_kind(
        &sandbox,
        &child,
        "lesson",
        "Chimney draft measured",
        "Two pascals at noon",
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &child,
            "--to",
            &mother,
            "--reason",
            "It belongs to the app work",
        ],
    )?;
    let both = show(&sandbox, None, Some(&mother))?;
    assert_eq!(
        lines_with(&both, &format!("  {child} | open | Home step")),
        1,
        "{both:?}"
    );
    assert_eq!(
        lines_with(
            &both,
            &format!("  #{verdict} | {child} | Hidden home verdict")
        ),
        1
    );
    assert_eq!(lines_with(&both, "    > Never shown to the app agent"), 1);
    assert_eq!(lines_with(&both, "other memories in this line: 1 | "), 1);
    let tied = ask(&sandbox, "tia", None, Some(&mother))?;
    assert_eq!(tied.code, 0, "{tied:?}");
    assert_eq!(
        lines_with(&tied, &format!("ladder {mother} | work {mother} | given")),
        1
    );
    for hidden in [
        child.as_str(),
        "Home step",
        "Hidden home verdict",
        "Never shown",
        "Chimney",
        "more rungs",
        "other memories",
    ] {
        assert_eq!(lines_with(&tied, hidden), 0, "{hidden}: {tied:?}");
    }
    assert_eq!(lines_with(&tied, "decisions: none"), 1);
    assert_eq!(lines_with(&tied, "rungs of"), 0);
    let direct = ask(&sandbox, "tia", None, Some(&child))?;
    assert_eq!(direct.code, 1, "{direct:?}");
    assert!(!direct.all().contains("Home step"));
    Ok(())
}

// moving points the rung of the session at the task that moved: the ladder without a task shows it in its new mother,
// marked, with the one that was the rung as its brother; a move with no session leaves the rung of another session.
#[test]
fn moving_points_the_ladder_at_the_task_that_moved() -> TestResult {
    let (sandbox, _) = ready()?;
    let drain = open_plain(&sandbox, None, "Drain work")?;
    let bracket = open_plain(&sandbox, Some(&drain), "Hang the brackets")?;
    let pipe = open_plain(&sandbox, None, "Attach downpipe")?;
    let rails = open_plain(&sandbox, None, "Sand the rails")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &bracket])?;
    assert_eq!(rung(&sandbox, "s1")?, bracket);
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &[
            "move",
            &pipe,
            "--to",
            &drain,
            "--reason",
            "It is drain work",
        ],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, pipe);
    let out = show(&sandbox, Some("s1"), None)?;
    assert_eq!(
        lines_with(&out, &format!("ladder {pipe} | work {drain} | session")),
        1,
        "{out:?}"
    );
    assert_eq!(
        lines_with(&out, &format!("rungs of {drain} | Drain work:")),
        1
    );
    assert_eq!(
        lines_with(&out, &format!("  {pipe} | open | Attach downpipe <- here")),
        1
    );
    assert_eq!(
        lines_with(
            &out,
            &format!("  {bracket} | active | Hang the brackets | held by ana")
        ),
        1
    );
    assert_eq!(lines_with(&out, "<- here"), 1);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &rails,
            "--to",
            &drain,
            "--reason",
            "More drain work",
        ],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, pipe);
    // a move that is refused leaves the rung where it was
    said_in(
        &sandbox,
        "ana",
        "s1",
        1,
        &["move", &rails, "--to", &rails, "--reason", "Nowhere"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, pipe);
    Ok(())
}
