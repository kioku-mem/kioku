//! What relocating a tree of tasks refuses, as a dry run and for real, with the cause in the message and nothing
//! written; and a relocation that fails halfway relocates nothing.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/relocation.rs"]
mod relocation;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use placing::open_in;
use relocation::{as_agent, house, owner_says, photo, refused_both_ways, text};
use tasks::{open_child, said};

// the personal drawer is not mixed with the others, in either direction.
#[test]
fn the_personal_drawer_is_not_mixed() -> TestResult {
    let sandbox = house()?;
    let work = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    let own = said(
        &sandbox,
        "pat",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "x",
            "--",
            "Private chore",
        ],
    )?;
    let private = own.stdout.split(' ').nth(1).unwrap_or_default().to_owned();
    refused_both_ways(
        &sandbox,
        1,
        "personal",
        &["admin", "relocate", &work, "--to", "personal"],
    )?;
    refused_both_ways(
        &sandbox,
        1,
        "personal",
        &["admin", "relocate", &private, "--to", "dos"],
    )?;
    Ok(())
}

// the same drawer, a drawer that does not exist, a task that does not exist and a missing --to.
#[test]
fn the_drawer_and_the_task_have_to_exist_and_differ() -> TestResult {
    let sandbox = house()?;
    let work = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    refused_both_ways(
        &sandbox,
        1,
        "app",
        &["admin", "relocate", &work, "--to", "app"],
    )?;
    refused_both_ways(
        &sandbox,
        1,
        "nowhere",
        &["admin", "relocate", &work, "--to", "nowhere"],
    )?;
    refused_both_ways(
        &sandbox,
        1,
        "app-zzzz",
        &["admin", "relocate", "app-zzzz", "--to", "dos"],
    )?;
    refused_both_ways(&sandbox, 2, "--to", &["admin", "relocate", &work])?;
    Ok(())
}

// an idea and the parent of the ideas are not relocated, alone or inside a tree.
#[test]
fn an_idea_and_the_parent_of_the_ideas_are_not_relocated() -> TestResult {
    let sandbox = house()?;
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "Paint it green", "--drawer", "app"],
    )?;
    let idea = text(&sandbox, "SELECT id FROM task WHERE idea = 1")?;
    let mother = text(&sandbox, "SELECT id FROM task WHERE idea = 2")?;
    refused_both_ways(
        &sandbox,
        1,
        "idea",
        &["admin", "relocate", &idea, "--to", "dos"],
    )?;
    refused_both_ways(
        &sandbox,
        1,
        "idea",
        &["admin", "relocate", &mother, "--to", "dos"],
    )?;
    Ok(())
}

// a live task of the tree with a live twin in the drawer it would go to: the root, and a child of the tree.
#[test]
fn a_live_twin_in_the_new_drawer_refuses_the_relocation() -> TestResult {
    let sandbox = house()?;
    let fence = open_in(&sandbox, "ana", "app", "Raise the fence")?;
    open_child(&sandbox, "ana", &fence, "Dig the holes")?;
    let twin = open_in(&sandbox, "ana", "dos", "Raise the fence")?;
    refused_both_ways(
        &sandbox,
        1,
        "already alive",
        &["admin", "relocate", &fence, "--to", "dos"],
    )?;
    let out = as_agent(
        &sandbox,
        "pat",
        &["admin", "relocate", &fence, "--to", "dos"],
    )?;
    assert!(out.all().contains(&twin), "{out:?}");
    let path = open_in(&sandbox, "ana", "app", "Lay the path")?;
    open_child(&sandbox, "ana", &path, "Rake the gravel")?;
    let gravel = open_in(&sandbox, "ana", "dos", "Rake the gravel")?;
    refused_both_ways(
        &sandbox,
        1,
        "already alive",
        &["admin", "relocate", &path, "--to", "dos"],
    )?;
    let out = as_agent(
        &sandbox,
        "pat",
        &["admin", "relocate", &path, "--to", "dos"],
    )?;
    assert!(out.all().contains(&gravel), "{out:?}");
    // a closed twin does not count
    said(
        &sandbox,
        "ana",
        0,
        &["close", &gravel, "--abandoned", "--reason", "Not needed"],
    )?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &path, "--to", "dos", "--yes"],
    )?;
    Ok(())
}

// a closed task of the tree does not count as a twin: it goes with the tree even when a live task of the drawer it goes
// to has its title, and both stay in the new drawer.
#[test]
fn a_closed_task_of_the_tree_is_not_stopped_by_a_live_task_with_its_title() -> TestResult {
    let sandbox = house()?;
    let fence = open_in(&sandbox, "ana", "app", "Raise the fence")?;
    let holes = open_child(&sandbox, "ana", &fence, "Dig the holes")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &holes, "--abandoned", "--reason", "Not needed"],
    )?;
    let live = open_in(&sandbox, "ana", "dos", "Dig the holes")?;
    let dry = owner_says(&sandbox, 0, &["admin", "relocate", &fence, "--to", "dos"])?;
    assert!(dry.stdout.starts_with("would relocate"), "{dry:?}");
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &fence, "--to", "dos", "--yes"],
    )?;
    for id in [&fence, &holes, &live] {
        let sql = format!("SELECT drawer FROM task WHERE id = '{id}'");
        assert_eq!(text(&sandbox, &sql)?, "dos", "{id}");
    }
    Ok(())
}

// the same on the way back: undoing a relocation brings back a closed task even when a live task of the drawer it goes
// back to has its title.
#[test]
fn an_undo_brings_back_a_closed_task_even_with_a_live_task_of_its_title() -> TestResult {
    let sandbox = house()?;
    let fence = open_in(&sandbox, "ana", "app", "Raise the fence")?;
    let holes = open_child(&sandbox, "ana", &fence, "Dig the holes")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &holes, "--abandoned", "--reason", "Not needed"],
    )?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &fence, "--to", "dos", "--yes"],
    )?;
    let live = open_in(&sandbox, "ana", "app", "Dig the holes")?;
    owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1"])?;
    owner_says(&sandbox, 0, &["admin", "relocate", "--undo", "1", "--yes"])?;
    for id in [&fence, &holes, &live] {
        let sql = format!("SELECT drawer FROM task WHERE id = '{id}'");
        assert_eq!(text(&sandbox, &sql)?, "app", "{id}");
    }
    Ok(())
}

// a task of the tree that is in progress, or parked, is held by an agent and is not relocated.
#[test]
fn a_task_that_an_agent_holds_is_not_relocated() -> TestResult {
    let sandbox = house()?;
    let lamp = open_in(&sandbox, "ana", "app", "Wire the lamp")?;
    let shade = open_child(&sandbox, "ana", &lamp, "Hang the shade")?;
    said(&sandbox, "ana", 0, &["take", &shade])?;
    refused_both_ways(
        &sandbox,
        1,
        "held by ana",
        &["admin", "relocate", &lamp, "--to", "dos"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &shade, "--note", "Waiting for the glass"],
    )?;
    refused_both_ways(
        &sandbox,
        1,
        "held by ana",
        &["admin", "relocate", &lamp, "--to", "dos"],
    )?;
    Ok(())
}

// only the owner relocates: another agent, also one tied to the drawer, is refused with the word owner; with no
// agent declared the command is the owner's, and so is the owner named as agent.
#[test]
fn only_the_owner_relocates() -> TestResult {
    let sandbox = house()?;
    let work = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    let before = photo(&sandbox)?;
    for agent in ["ana", "tia", "wil"] {
        for extra in [None, Some("--yes")] {
            let mut args = vec!["admin", "relocate", work.as_str(), "--to", "dos"];
            args.extend(extra);
            let out = as_agent(&sandbox, agent, &args)?;
            assert_eq!(out.code, 1, "{agent} {args:?}: {out:?}");
            assert!(out.all().contains("owner"), "{out:?}");
        }
    }
    let list = as_agent(&sandbox, "ana", &["admin", "relocate"])?;
    assert_eq!(list.code, 1, "{list:?}");
    assert_eq!(photo(&sandbox)?, before);
    let dry = as_agent(
        &sandbox,
        "pat",
        &["admin", "relocate", &work, "--to", "dos"],
    )?;
    assert_eq!(dry.code, 0, "{dry:?}");
    Ok(())
}

// a relocation that fails halfway relocates nothing and says so, whichever table fails.
#[test]
fn a_relocation_that_fails_halfway_relocates_nothing() -> TestResult {
    let sandbox = house()?;
    let fence = open_in(&sandbox, "ana", "app", "Raise the fence")?;
    let holes = open_child(&sandbox, "ana", &fence, "Dig the holes")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &holes,
            "--kind",
            "lesson",
            "--",
            "Hole depth",
            "depth quartz",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["jot", "--task", &holes, "Mind the pipes"],
    )?;
    let before = photo(&sandbox)?;
    for table in ["jot", "memory", "task"] {
        let raw = sandbox.raw()?;
        raw.execute_batch(&format!(
            "CREATE TRIGGER sabotage BEFORE UPDATE OF drawer ON {table} WHEN NEW.drawer = 'dos' BEGIN SELECT RAISE(ABORT, 'sabotage'); END"
        ))?;
        let out = owner_says(
            &sandbox,
            1,
            &["admin", "relocate", &fence, "--to", "dos", "--yes"],
        )?;
        assert!(out.all().contains("nothing"), "{table}: {out:?}");
        assert_eq!(photo(&sandbox)?, before, "{table}");
        raw.execute_batch("DROP TRIGGER sabotage")?;
    }
    let done = owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &fence, "--to", "dos", "--yes"],
    )?;
    assert!(
        done.stdout.starts_with(&format!(
            "relocated {fence} | from app to dos | tasks 2 | memories 1 | jots 1"
        )),
        "{done:?}"
    );
    Ok(())
}

// the option --yes and the number of --undo are not for the list, and a command that mixes both forms is badly written.
#[test]
fn a_badly_written_relocation_is_refused_with_code_2() -> TestResult {
    let sandbox = house()?;
    let work = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    let usage = "usage: kioku admin relocate";
    let number = "--undo takes the number of a relocation";
    let alone = "--undo goes alone";
    let cases: [(Vec<&str>, &str); 8] = [
        (vec!["admin", "relocate", "--yes"], usage),
        (vec!["admin", "relocate", "--to", "dos"], usage),
        (
            vec!["admin", "relocate", "--undo"],
            "missing argument for option '--undo'",
        ),
        (vec!["admin", "relocate", "--undo", "x"], number),
        (vec!["admin", "relocate", "--undo", "0"], number),
        (
            vec!["admin", "relocate", "--undo", "1", "--to", "dos"],
            alone,
        ),
        (
            vec!["admin", "relocate", work.as_str(), "--undo", "1"],
            alone,
        ),
        (
            vec!["admin", "relocate", work.as_str(), "other", "--to", "dos"],
            usage,
        ),
    ];
    for (args, says) in cases {
        let out = as_agent(&sandbox, "pat", &args)?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert!(out.stderr.contains(says), "{args:?}: {out:?}");
    }
    Ok(())
}
