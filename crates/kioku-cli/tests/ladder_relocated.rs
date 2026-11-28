//! The ladder after a tree of tasks changes drawer: a work that still hangs from an area of the drawer it left names
//! that area only to who sees it; a work taken out of its area before the relocation has no area line; and the rung of a
//! session is the task it was, wherever the task lives now.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/relocation.rs"]
mod relocation;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use ladder::{ask, lines_with, show};
use placing::open_in;
use relocation::{house, owner_says};
use sessions::{rung, said_in};
use tasks::{open_child, opened_id, said};

/// Opens an area of the drawer `app`, as `ana`.
fn area(sandbox: &Sandbox) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Everything about roofs",
            "--name",
            "Roofs",
            "--drawer",
            "app",
            "--new",
            "--why",
            "Because it is needed",
        ],
    )?;
    Ok(opened_id(&out))
}

/// An agent tied to the drawer `dos`, where the trees go.
fn tie_to_dos(sandbox: &Sandbox) -> TestResult {
    let tied = sandbox
        .kioku(&["admin", "agent", "add", "uma", "--drawer", "dos"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    Ok(())
}

fn relocate(sandbox: &Sandbox, task: &str) -> TestResult {
    owner_says(
        sandbox,
        0,
        &["admin", "relocate", task, "--to", "dos", "--yes"],
    )?;
    Ok(())
}

// a work that no order can take out of its area goes to another drawer and still hangs from the area, which stays where
// it was: who sees both drawers is told the area, and an agent tied to the new drawer is not told that the area exists,
// neither its name, nor its id, nor its title.
#[test]
fn a_relocated_work_names_its_area_only_to_who_sees_it() -> TestResult {
    let sandbox = house()?;
    tie_to_dos(&sandbox)?;
    let roofs = area(&sandbox)?;
    let tiles = open_child(&sandbox, "ana", &roofs, "Mend the tiles")?;
    let joints = open_child(&sandbox, "ana", &tiles, "Seal the joints")?;
    relocate(&sandbox, &tiles)?;
    let all = show(&sandbox, None, Some(&joints))?;
    assert_eq!(
        lines_with(&all, &format!("ladder {joints} | work {tiles} | given")),
        1,
        "{all:?}"
    );
    assert_eq!(
        lines_with(&all, &format!("area: Roofs ({roofs}) | kioku show {roofs}")),
        1,
        "{all:?}"
    );
    let tied = ask(&sandbox, "uma", None, Some(&joints))?;
    assert_eq!(tied.code, 0, "{tied:?}");
    assert_eq!(
        lines_with(&tied, &format!("ladder {joints} | work {tiles} | given")),
        1,
        "{tied:?}"
    );
    assert_eq!(lines_with(&tied, "area:"), 0, "{tied:?}");
    for hidden in [roofs.as_str(), "roofs", "Roofs"] {
        assert!(!tied.stdout.contains(hidden), "{hidden}: {tied:?}");
    }
    Ok(())
}

// a work taken out of its area before the relocation hangs from no area afterwards: nobody is told one, and the work of
// the ladder is the one it hangs from now for who sees it and the work itself for who does not.
#[test]
fn a_work_taken_out_of_its_area_first_has_no_area_line_after_the_relocation() -> TestResult {
    let sandbox = house()?;
    tie_to_dos(&sandbox)?;
    let roofs = area(&sandbox)?;
    let tiles = open_child(&sandbox, "ana", &roofs, "Mend the tiles")?;
    let joints = open_child(&sandbox, "ana", &tiles, "Seal the joints")?;
    let yard = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &tiles,
            "--to",
            &yard,
            "--reason",
            "Not a roof topic",
        ],
    )?;
    relocate(&sandbox, &tiles)?;
    let all = show(&sandbox, None, Some(&joints))?;
    assert_eq!(
        lines_with(&all, &format!("ladder {joints} | work {yard} | given")),
        1,
        "{all:?}"
    );
    assert_eq!(lines_with(&all, "area:"), 0, "{all:?}");
    let tied = ask(&sandbox, "uma", None, Some(&joints))?;
    assert_eq!(tied.code, 0, "{tied:?}");
    assert_eq!(
        lines_with(&tied, &format!("ladder {joints} | work {tiles} | given")),
        1,
        "{tied:?}"
    );
    assert_eq!(lines_with(&tied, "area:"), 0, "{tied:?}");
    assert!(!tied.stdout.contains(&yard), "{tied:?}");
    Ok(())
}

// the rung of a session is the task it was: relocating does not change it. A task that a session took is held and is
// not relocated; a task that sessions only touched is, and their rung stays on it: who sees the new drawer reads the same
// ladder, and an agent that sees only the old drawer is answered as for a task that does not exist.
#[test]
fn the_rung_of_a_session_stays_on_the_task_that_was_relocated() -> TestResult {
    let sandbox = house()?;
    let tiles = open_in(&sandbox, "ana", "app", "Mend the tiles")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &tiles])?;
    let refused = owner_says(
        &sandbox,
        1,
        &["admin", "relocate", &tiles, "--to", "dos", "--yes"],
    )?;
    assert!(refused.all().contains("held by"), "{refused:?}");
    assert_eq!(rung(&sandbox, "s1")?, tiles);
    let gate = open_in(&sandbox, "ana", "app", "Fix the gate")?;
    said_in(&sandbox, "ana", "s2", 0, &["note", &gate, "a word"])?;
    said_in(&sandbox, "tia", "s3", 0, &["note", &gate, "a word"])?;
    assert_eq!(rung(&sandbox, "s2")?, gate);
    assert_eq!(rung(&sandbox, "s3")?, gate);
    relocate(&sandbox, &gate)?;
    assert_eq!(rung(&sandbox, "s2")?, gate);
    assert_eq!(rung(&sandbox, "s3")?, gate);
    let same = ask(&sandbox, "ana", Some("s2"), None)?;
    assert_eq!(same.code, 0, "{same:?}");
    assert_eq!(
        lines_with(&same, &format!("ladder {gate} | work {gate} | session")),
        1,
        "{same:?}"
    );
    let old = ask(&sandbox, "tia", Some("s3"), None)?;
    let none = ask(&sandbox, "tia", None, Some("home-zzzz"))?;
    assert_eq!(old.code, 1, "{old:?}");
    assert!(old.stdout.is_empty(), "{old:?}");
    assert_eq!(
        old.stderr.replace(&gate, "<id>"),
        none.stderr.replace("home-zzzz", "<id>")
    );
    assert_eq!(rung(&sandbox, "s3")?, gate);
    Ok(())
}
