//! What relocating a tree does when it meets an area and a task of the owner, by running the executable from outside:
//! an area stays in its drawer, a task that hangs from an area is refused with the order that takes it out of the area
//! (or goes, and says so, when no such order exists), a task of the owner goes with its tree and stays the owner's, and
//! an undo leaves every mark as it was.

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
use relocation::{as_agent, house, owner_says, refused_both_ways, text};
use tasks::{open_child, opened_id, said};

/// Opens an area of the drawer `app`, as `ana`.
fn area(sandbox: &Sandbox, title: &str, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            title,
            "--name",
            name,
            "--drawer",
            "app",
            "--new",
            "--why",
            "Because it is needed",
        ],
    )?;
    Ok(opened_id(&out))
}

/// Opens a task of the owner in the drawer `app`, as `ana`.
fn owner_task(sandbox: &Sandbox, title: &str) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--drawer",
            "app",
            "--new",
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

/// Where each task is and what marks it carries, as one line: the drawer, the mother, the state, the holder, the mark of
/// the owner and the mark of the area.
fn marks(sandbox: &Sandbox) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        "SELECT group_concat(id || ' ' || drawer || ' ' || coalesce(parent, '-') || ' ' || state || ' ' || \
         coalesce(holder, '-') || ' ' || for_owner || ' ' || area, ' / ') FROM (SELECT * FROM task ORDER BY id)",
    )
}

// an area is not relocated, alone or with the tasks that hang from it; the refusal says area and gives the way, in a
// dry run and for real, and nothing is written.
#[test]
fn an_area_is_not_relocated_alone_or_with_its_tree() -> TestResult {
    let sandbox = house()?;
    let roofs = area(&sandbox, "Everything about roofs", "Roofs")?;
    let args = ["admin", "relocate", &roofs, "--to", "dos"];
    refused_both_ways(&sandbox, 1, "area", &args)?;
    let out = owner_says(&sandbox, 1, &args)?;
    assert!(out.all().contains(&roofs), "{out:?}");
    assert!(out.all().contains("kioku move"), "{out:?}");
    open_child(&sandbox, "ana", &roofs, "Mend the tiles")?;
    open_child(&sandbox, "ana", &roofs, "Clean the gutters")?;
    refused_both_ways(&sandbox, 1, "area", &args)?;
    assert_eq!(text(&sandbox, "SELECT count(*) FROM relocation")?, "0");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT drawer FROM task WHERE id = '{roofs}'")
        )?,
        "app"
    );
    Ok(())
}

// a task that hangs from an area is refused with the order that takes it out of the area, written with the ids; after
// that order it is relocated; the area stays where it was.
#[test]
fn a_task_that_hangs_from_an_area_is_refused_with_the_order_that_takes_it_out() -> TestResult {
    let sandbox = house()?;
    let roofs = area(&sandbox, "Everything about roofs", "Roofs")?;
    let tiles = open_child(&sandbox, "ana", &roofs, "Mend the tiles")?;
    let yard = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    let args = ["admin", "relocate", &tiles, "--to", "dos"];
    refused_both_ways(&sandbox, 1, "area", &args)?;
    let out = owner_says(&sandbox, 1, &args)?;
    let order = format!("kioku move {tiles} --to {yard} --reason");
    assert!(out.all().contains(&roofs), "{out:?}");
    assert!(out.all().contains(&order), "{out:?}");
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
    let dry = owner_says(&sandbox, 0, &args)?;
    assert!(dry.stdout.starts_with("would relocate"), "{dry:?}");
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &tiles, "--to", "dos", "--yes"],
    )?;
    let place = |id: &str| {
        text(
            &sandbox,
            &format!("SELECT drawer FROM task WHERE id = '{id}'"),
        )
    };
    assert_eq!(place(&tiles)?, "dos");
    assert_eq!(place(&roofs)?, "app");
    Ok(())
}

// when no order can take the task out of its area, because no other task of work is left in the drawer, the task goes
// and says that it still hangs from the area; the area stays; the history says so; it can come home to its area.
#[test]
fn a_task_that_hangs_from_an_area_with_no_way_out_is_relocated_and_says_so() -> TestResult {
    let sandbox = house()?;
    let roofs = area(&sandbox, "Everything about roofs", "Roofs")?;
    let tiles = open_child(&sandbox, "ana", &roofs, "Mend the tiles")?;
    let args = ["admin", "relocate", &tiles, "--to", "dos"];
    let dry = owner_says(&sandbox, 0, &args)?;
    let line = format!("hangs from area {roofs}");
    assert!(dry.stdout.contains(&line), "{dry:?}");
    let mut yes = args.to_vec();
    yes.push("--yes");
    let done = owner_says(&sandbox, 0, &yes)?;
    assert!(done.stdout.contains(&line), "{done:?}");
    let place = |id: &str| {
        text(
            &sandbox,
            &format!("SELECT drawer FROM task WHERE id = '{id}'"),
        )
    };
    assert_eq!(place(&tiles)?, "dos");
    assert_eq!(place(&roofs)?, "app");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{tiles}'")
        )?,
        roofs
    );
    let history = said(&sandbox, "ana", 0, &["history", &tiles])?;
    assert!(history.stdout.contains(&line), "{history:?}");
    // its mother is an area of another drawer now: nothing refuses it, and it can come home
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &tiles, "--to", "app", "--yes"],
    )?;
    assert_eq!(place(&tiles)?, "app");
    Ok(())
}

// a task of the owner that the owner holds parked is relocated with its tree, with no phrase, and stays the owner's;
// a task that another agent holds parked is still refused with the name of the agent.
#[test]
fn a_task_of_the_owner_is_relocated_with_its_tree_and_stays_the_owners() -> TestResult {
    let sandbox = house()?;
    let permit = owner_task(&sandbox, "Sign the permit")?;
    let stamp = open_child(&sandbox, "ana", &permit, "Fetch the stamp")?;
    let before = marks(&sandbox)?;
    let args = ["admin", "relocate", &permit, "--to", "dos"];
    let dry = owner_says(&sandbox, 0, &args)?;
    assert!(dry.stdout.starts_with("would relocate"), "{dry:?}");
    assert_eq!(marks(&sandbox)?, before);
    let done = owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &permit, "--to", "dos", "--yes"],
    )?;
    assert!(done.stdout.contains("tasks 2"), "{done:?}");
    for id in [&permit, &stamp] {
        let sql = format!("SELECT drawer FROM task WHERE id = '{id}'");
        assert_eq!(text(&sandbox, &sql)?, "dos", "{id}");
    }
    let sql = format!(
        "SELECT for_owner || ' ' || state || ' ' || holder FROM task WHERE id = '{permit}'"
    );
    assert_eq!(text(&sandbox, &sql)?, "1 parked pat");
    let lamp = open_in(&sandbox, "ana", "app", "Wire the lamp")?;
    said(&sandbox, "ana", 0, &["take", &lamp])?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &lamp, "--note", "Waiting for the glass"],
    )?;
    refused_both_ways(
        &sandbox,
        1,
        "held by ana",
        &["admin", "relocate", &lamp, "--to", "dos"],
    )?;
    Ok(())
}

// the owner is the only one who relocates, so the exception of the owner's task is not one for anybody else.
#[test]
fn an_agent_does_not_relocate_a_task_of_the_owner() -> TestResult {
    let sandbox = house()?;
    let permit = owner_task(&sandbox, "Sign the permit")?;
    let out = as_agent(
        &sandbox,
        "ana",
        &["admin", "relocate", &permit, "--to", "dos"],
    )?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.all().contains("owner"), "{out:?}");
    Ok(())
}

// an undo leaves every mark as it was: the owner's task goes back parked and held by the owner, the task of the area
// goes back to hang from it, and the area never moved.
#[test]
fn an_undo_leaves_the_marks_as_they_were() -> TestResult {
    let sandbox = house()?;
    let roofs = area(&sandbox, "Everything about roofs", "Roofs")?;
    let tiles = open_child(&sandbox, "ana", &roofs, "Mend the tiles")?;
    let permit = owner_task(&sandbox, "Sign the permit")?;
    open_child(&sandbox, "ana", &permit, "Fetch the stamp")?;
    let before = marks(&sandbox)?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &permit, "--to", "dos", "--yes"],
    )?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &tiles, "--to", "dos", "--yes"],
    )?;
    assert_ne!(marks(&sandbox)?, before);
    owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "2", "--yes"])?;
    owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1", "--yes"])?;
    assert_eq!(marks(&sandbox)?, before);
    Ok(())
}
