//! Undoing a relocation with the same command and --undo: a dry run by default, with what was saved after the
//! relocation, writing the return down; what was born after stays; a later relocation, a second undo and the undo of a
//! return are refused.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/relocation.rs"]
mod relocation;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use placing::open_in;
use relocation::{as_agent, house, owner, owner_says, photo, text};
use tasks::{open_child, said};

fn drawer_of(sandbox: &Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT drawer FROM task WHERE id = '{id}'"),
    )
}

fn saved(sandbox: &Sandbox, task: &str, title: &str, body: &str) -> TestResult {
    said(
        sandbox,
        "ana",
        0,
        &[
            "save", "--task", task, "--kind", "lesson", "--", title, body,
        ],
    )?;
    Ok(())
}

/// Dry run and real undo must both be refused with `code`, saying `says`, and write nothing.
fn undo_refused(sandbox: &Sandbox, code: i32, says: &str, number: &str) -> TestResult {
    let before = photo(sandbox)?;
    for yes in [false, true] {
        let mut args = vec!["admin", "relocate", "--undo", number];
        if yes {
            args.push("--yes");
        }
        let out = owner(sandbox, &args)?;
        assert_eq!(out.code, code, "{args:?}: {out:?}");
        assert!(
            out.all().contains(says),
            "{args:?} must say {says}: {out:?}"
        );
        assert_eq!(photo(sandbox)?, before, "{args:?} left something written");
    }
    Ok(())
}

/// The ids that the undo tests look at.
struct Moved {
    r: String,
    c: String,
    door: String,
    s: String,
    timber: String,
    born: String,
}

/// A house where the tree r (with c and door) was relocated from app to dos, and after that a lesson and a jot were
/// saved in it, a task was born under it and the door moved out to the task timber of dos.
fn moved() -> Result<(Sandbox, Moved), Box<dyn std::error::Error>> {
    let sandbox = house()?;
    let timber = open_in(&sandbox, "ana", "dos", "Order the timber")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--drawer",
            "dos",
            "--kind",
            "lesson",
            "--",
            "Timber stock",
            "stock oak",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["jot", "--drawer", "dos", "A loose jot of dos"],
    )?;
    let r = open_in(&sandbox, "ana", "app", "Build the shed")?;
    let c = open_child(&sandbox, "ana", &r, "Pour the base")?;
    let door = open_child(&sandbox, "ana", &r, "Fit the door")?;
    let s = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    saved(&sandbox, &r, "Shed footing", "footing quartz")?;
    said(&sandbox, "ana", 0, &["jot", "--task", &c, "Mind the level"])?;
    let first = owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &r, "--to", "dos", "--yes"],
    )?;
    assert_eq!(
        first.stdout,
        format!(
            "relocated {r} | from app to dos | tasks 3 | memories 1 | jots 1 | relocation #1\n"
        )
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT count(*) FROM relocation_row WHERE relocation = 1"
        )?,
        "5"
    );
    // after the relocation: a lesson and a jot in the tree, a task born under it, and a child that moves out
    saved(&sandbox, &r, "Roof battens", "battens nailed")?;
    said(
        &sandbox,
        "ana",
        0,
        &["jot", "--task", &c, "Check the slope"],
    )?;
    let born = open_child(&sandbox, "ana", &r, "Paint the walls")?;
    assert_eq!(drawer_of(&sandbox, &born)?, "dos");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &door,
            "--to",
            &timber,
            "--reason",
            "The door goes with the timber order",
        ],
    )?;
    Ok((
        sandbox,
        Moved {
            r,
            c,
            door,
            s,
            timber,
            born,
        },
    ))
}

// the dry run says what would come back, with what was saved after the relocation, and writes nothing.
#[test]
fn an_undo_without_yes_says_what_would_come_back_and_writes_nothing() -> TestResult {
    let (sandbox, _) = moved()?;
    let before = photo(&sandbox)?;
    let dry = owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1"])?;
    assert!(
        dry.stdout.starts_with(
            "would undo relocation #1 | from dos back to app | tasks 3 | memories 2 | jots 2\n"
        ),
        "{dry:?}"
    );
    assert!(dry.stdout.contains("--yes"), "{dry:?}");
    assert_eq!(photo(&sandbox)?, before);
    Ok(())
}

// undoing brings back what the relocation moved, and what was saved in those tasks after it, and leaves where it is
// what was already in the other drawer and the task that was born there afterwards.
#[test]
fn an_undo_brings_back_what_was_moved_and_what_was_saved_after() -> TestResult {
    let (
        sandbox,
        Moved {
            r,
            c,
            door,
            s,
            timber,
            born,
        },
    ) = moved()?;
    let done = owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1", "--yes"])?;
    assert_eq!(
        done.stdout,
        "undid relocation #1 | from dos back to app | tasks 3 | memories 2 | jots 2 | relocation #2\n"
    );
    for id in [&r, &c, &door, &s] {
        assert_eq!(drawer_of(&sandbox, id)?, "app", "{id}");
    }
    assert_eq!(drawer_of(&sandbox, &timber)?, "dos");
    assert_eq!(
        drawer_of(&sandbox, &born)?,
        "dos",
        "a task born after stays where it was born"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{door}'")
        )?,
        timber
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT drawer FROM memory WHERE title = 'Timber stock'"
        )?,
        "dos"
    );
    assert_eq!(
        text(&sandbox, "SELECT count(*) FROM memory WHERE drawer = 'app'")?,
        "2"
    );
    assert_eq!(
        text(&sandbox, "SELECT count(*) FROM jot WHERE drawer = 'app'")?,
        "2"
    );
    assert_eq!(
        text(&sandbox, "SELECT count(*) FROM jot WHERE drawer = 'dos'")?,
        "1"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT count(*) FROM relocation_row WHERE relocation = 2"
        )?,
        "7"
    );
    Ok(())
}

// the return is written down in the history, in the list and in the refusals that follow: a relocation is undone once, a
// return is not undone, and a number that does not exist is named.
#[test]
fn the_return_is_written_down_and_a_relocation_is_undone_once() -> TestResult {
    let sandbox = house()?;
    let r = open_in(&sandbox, "ana", "app", "Build the shed")?;
    open_child(&sandbox, "ana", &r, "Pour the base")?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &r, "--to", "dos", "--yes"],
    )?;
    owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1", "--yes"])?;
    let history = said(&sandbox, "bo", 0, &["history", &r])?;
    assert!(
        history
            .stdout
            .contains("| pat | relocated | from dos to app | undo of #1\n"),
        "{history:?}"
    );
    assert!(
        history
            .stdout
            .contains("| pat | relocated | from app to dos | relocation #1\n"),
        "{history:?}"
    );
    let listed = owner_says(&sandbox, 0, &["admin", "relocate"])?;
    assert_eq!(
        listed.stdout,
        format!(
            "relocation #1 | {r} | from app to dos | tasks 2\nrelocation #2 | {r} | from dos to app | tasks 2 | undo of #1\n"
        )
    );
    undo_refused(&sandbox, 1, "already", "1")?;
    undo_refused(&sandbox, 1, "undo", "2")?;
    undo_refused(&sandbox, 1, "99", "99")?;
    Ok(())
}

// the tree can be relocated again after the undo; the task born in the other drawer stays and makes the border.
#[test]
fn the_tree_can_be_relocated_again_and_the_task_born_after_makes_the_border() -> TestResult {
    let sandbox = house()?;
    let r = open_in(&sandbox, "ana", "app", "Build the shed")?;
    open_child(&sandbox, "ana", &r, "Pour the base")?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &r, "--to", "dos", "--yes"],
    )?;
    let born = open_child(&sandbox, "ana", &r, "Paint the walls")?;
    owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1", "--yes"])?;
    let dry = owner_says(&sandbox, 0, &["admin", "relocate", &r, "--to", "dos"])?;
    assert!(
        dry.stdout.contains(&format!("stays {born} | drawer dos\n")),
        "{dry:?}"
    );
    assert!(
        dry.stdout
            .starts_with(&format!("would relocate {r} | from app to dos | tasks 2 |")),
        "{dry:?}"
    );
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &r, "--to", "dos", "--yes"],
    )?;
    Ok(())
}

// a later relocation of a thing that the first one moved blocks the undo of the first and names the later one; the
// undo of the later one lets it through.
#[test]
fn a_later_relocation_blocks_the_undo_of_the_first() -> TestResult {
    let sandbox = house()?;
    let r2 = open_in(&sandbox, "ana", "app", "Raise the fence")?;
    let c2 = open_child(&sandbox, "ana", &r2, "Dig the holes")?;
    saved(&sandbox, &c2, "Hole depth", "depth quartz")?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &r2, "--to", "dos", "--yes"],
    )?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &c2, "--to", "tres", "--yes"],
    )?;
    undo_refused(&sandbox, 1, "relocation #2", "1")?;
    assert_eq!(drawer_of(&sandbox, &r2)?, "dos");
    assert_eq!(drawer_of(&sandbox, &c2)?, "tres");
    let second = owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "2", "--yes"])?;
    assert!(second.stdout.contains("| relocation #3\n"), "{second:?}");
    let first = owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1", "--yes"])?;
    assert!(first.stdout.contains("| relocation #4\n"), "{first:?}");
    assert_eq!(drawer_of(&sandbox, &r2)?, "app");
    assert_eq!(drawer_of(&sandbox, &c2)?, "app");
    Ok(())
}

// the undo is refused while an agent holds a task that would go back, or while a live twin of one stands in the drawer
// it would go back to; and only the owner undoes.
#[test]
fn an_undo_is_refused_for_a_held_task_a_twin_and_who_is_not_the_owner() -> TestResult {
    let sandbox = house()?;
    let r = open_in(&sandbox, "ana", "app", "Build the shed")?;
    let c = open_child(&sandbox, "ana", &r, "Pour the base")?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &r, "--to", "dos", "--yes"],
    )?;
    for agent in ["ana", "tia"] {
        let out = as_agent(
            &sandbox,
            agent,
            &["admin", "relocate", "--undo", "1", "--yes"],
        )?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.all().contains("owner"), "{out:?}");
    }
    said(&sandbox, "ana", 0, &["take", &c])?;
    undo_refused(&sandbox, 1, "held by ana", "1")?;
    said(&sandbox, "ana", 0, &["park", &c, "--note", "Waiting"])?;
    undo_refused(&sandbox, 1, "held by ana", "1")?;
    // a task like the root appears in app while the tree is away
    let twin = open_in(&sandbox, "bo", "app", "Build the shed")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &c, "--abandoned", "--reason", "Not needed"],
    )?;
    let out = owner(&sandbox, &["admin", "relocate", "--undo", "1"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.all().contains("already alive") && out.all().contains(&twin),
        "{out:?}"
    );
    Ok(())
}
