//! Moving a task under another parent: what it says, what goes with the task, what the history keeps and what is
//! refused with its way forward.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use placing::{rejected, save_in};
use tasks::{open, open_child, ready, said, take, text};

fn mother_of(sandbox: &harness::Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT parent FROM task WHERE id = '{id}'"),
    )
}

// moving hangs a task under the new parent with its children, its memories and its state; the answer says the task,
// the parent it leaves and the one it goes to, and the way to the history; the parent it leaves lives on.
#[test]
fn a_task_hangs_from_another_parent_and_takes_its_children_and_memories() -> TestResult {
    let (sandbox, _) = ready()?;
    let orchard = open(&sandbox, "ana", "Orchard")?;
    let barn = open(&sandbox, "ana", "Barn")?;
    let prune = open_child(&sandbox, "ana", &orchard, "Prune trees")?;
    let shears = open_child(&sandbox, "ana", &prune, "Buy shears")?;
    save_in(&sandbox, "ana", &prune, "Timing")?;
    save_in(&sandbox, "ana", &shears, "Brand")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &prune,
            "--to",
            &barn,
            "--reason",
            "The barn owns it",
        ],
    )?;
    let mut lines = out.stdout.lines();
    assert_eq!(
        lines.next(),
        Some(format!("moved {prune} | from {orchard} to {barn}").as_str())
    );
    assert_eq!(
        lines.next(),
        Some(format!("see the whole history with: kioku history {prune}").as_str())
    );
    assert_eq!(lines.next(), None);
    assert_eq!(mother_of(&sandbox, &prune)?, barn);
    assert_eq!(mother_of(&sandbox, &shears)?, prune);
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(task, ',') FROM (SELECT task FROM memory ORDER BY id)"
        )?,
        format!("{prune},{shears}")
    );
    let show = said(&sandbox, "bo", 0, &["show", &prune])?;
    assert!(
        show.stdout.contains(&format!("parent: {barn} | Barn\n")),
        "{show:?}"
    );
    assert!(
        show.stdout
            .contains(&format!("child {shears} | open | Buy shears\n"))
    );
    let barn_card = said(&sandbox, "bo", 0, &["show", &barn])?;
    assert!(
        barn_card
            .stdout
            .contains(&format!("child {prune} | open | Prune trees\n"))
    );
    let orchard_card = said(&sandbox, "bo", 0, &["show", &orchard])?;
    assert!(!orchard_card.stdout.contains(&prune), "{orchard_card:?}");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT state FROM task WHERE id = '{orchard}'")
        )?,
        "open",
        "the parent it left lives on, with no children"
    );
    Ok(())
}

// a task with no parent says so, and one with a parent hangs from a task that has none; the three histories carry
// the reason, the task and the two parents.
#[test]
fn the_history_of_the_task_and_of_both_parents_keeps_the_move_and_its_reason() -> TestResult {
    let (sandbox, _) = ready()?;
    let orchard = open(&sandbox, "ana", "Orchard")?;
    let barn = open(&sandbox, "ana", "Barn")?;
    let prune = open_child(&sandbox, "ana", &orchard, "Prune trees")?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &[
            "move",
            &barn,
            "--to",
            &orchard,
            "--reason",
            "Part of the orchard",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("moved {barn} | from none to {orchard}").as_str())
    );
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &prune,
            "--to",
            &barn,
            "--reason",
            "The barn owns it",
        ],
    )?;
    let history = said(&sandbox, "pat", 0, &["history", &prune])?.stdout;
    assert!(
        history.lines().any(|line| line.contains("| ana | moved | ")
            && line.contains(&format!("from {orchard} to {barn}"))
            && line.ends_with("reason: The barn owns it")),
        "{history}"
    );
    let orchard_history = said(&sandbox, "pat", 0, &["history", &orchard])?.stdout;
    assert!(
        orchard_history
            .lines()
            .any(|line| line.contains("| bo | child_in | ")
                && line.contains(&format!("{barn} from none"))),
        "{orchard_history}"
    );
    assert!(
        orchard_history
            .lines()
            .any(|line| line.contains("| ana | child_out | ")
                && line.contains(&format!("{prune} to {barn}"))
                && line.ends_with("reason: The barn owns it")),
        "{orchard_history}"
    );
    let barn_history = said(&sandbox, "pat", 0, &["history", &barn])?.stdout;
    assert!(
        barn_history
            .lines()
            .any(|line| line.contains("| ana | child_in | ")
                && line.contains(&format!("{prune} from {orchard}"))),
        "{barn_history}"
    );
    assert!(
        barn_history
            .lines()
            .any(|line| line.contains("| bo | moved | ")
                && line.contains(&format!("from none to {orchard}"))),
        "{barn_history}"
    );
    Ok(())
}

// what a person writes comes out as data: a line break in the reason is shown escaped and fakes no line.
#[test]
fn a_line_break_in_the_reason_does_not_fake_a_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let orchard = open(&sandbox, "ana", "Orchard")?;
    let barn = open(&sandbox, "ana", "Barn")?;
    let prune = open_child(&sandbox, "ana", &orchard, "Prune trees")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &prune,
            "--to",
            &barn,
            "--reason",
            "Odd\nfake | ana | moved",
        ],
    )?;
    for id in [&prune, &orchard, &barn] {
        let history = said(&sandbox, "bo", 0, &["history", id])?.stdout;
        assert!(
            !history.lines().any(|line| line.starts_with("fake")),
            "{history}"
        );
        assert!(history.contains("Odd\\nfake"), "{history}");
    }
    Ok(())
}

// a move says what it needs: the reason and the parent are given, and a bad command line is code 2 and writes nothing.
#[test]
fn a_move_without_its_reason_or_its_destination_is_a_badly_written_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let orchard = open(&sandbox, "ana", "Orchard")?;
    let barn = open(&sandbox, "ana", "Barn")?;
    let out = rejected(&sandbox, "ana", 2, &["move", &barn, "--to", &orchard])?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        2,
        &["move", &barn, "--to", &orchard, "--reason", "   "],
    )?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        2,
        &["move", &barn, "--reason", "No parent"],
    )?;
    assert!(out.stderr.contains("--to"), "{out:?}");
    rejected(&sandbox, "ana", 2, &["move"])?;
    rejected(
        &sandbox,
        "ana",
        2,
        &[
            "move",
            &barn,
            &orchard,
            "--to",
            &orchard,
            "--reason",
            "Two tasks",
        ],
    )?;
    rejected(
        &sandbox,
        "ana",
        2,
        &[
            "move", &barn, "--to", &orchard, "--to", &orchard, "--reason", "Twice",
        ],
    )?;
    Ok(())
}

// a task does not go under its own child or grandchild, nor under itself, nor under the parent it hangs from.
#[test]
fn a_task_does_not_hang_from_itself_its_descendants_or_its_own_parent() -> TestResult {
    let (sandbox, _) = ready()?;
    let orchard = open(&sandbox, "ana", "Orchard")?;
    let prune = open_child(&sandbox, "ana", &orchard, "Prune trees")?;
    let shears = open_child(&sandbox, "ana", &prune, "Buy shears")?;
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &[
            "move",
            &orchard,
            "--to",
            &shears,
            "--reason",
            "Under a grandchild",
        ],
    )?;
    assert!(out.stderr.contains("hangs from"), "{out:?}");
    assert!(out.stderr.contains("cycle"), "{out:?}");
    assert!(out.stderr.contains(&shears), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &[
            "move",
            &orchard,
            "--to",
            &prune,
            "--reason",
            "Under a child",
        ],
    )?;
    assert!(out.stderr.contains("cycle"), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &["move", &prune, "--to", &prune, "--reason", "Under itself"],
    )?;
    assert!(out.stderr.contains("itself"), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &[
            "move",
            &prune,
            "--to",
            &orchard,
            "--reason",
            "Where it hangs",
        ],
    )?;
    assert!(out.stderr.contains("already hangs from"), "{out:?}");
    assert!(out.stderr.contains(&orchard), "{out:?}");
    Ok(())
}

// a closed task is not moved and the way is to reopen it; a closed parent takes nothing; a task or a parent that
// does not exist is said by its id; and the same task alive under the new parent stops the move.
#[test]
fn what_is_closed_what_does_not_exist_and_the_same_task_alive_stop_a_move() -> TestResult {
    let (sandbox, _) = ready()?;
    let orchard = open(&sandbox, "ana", "Orchard")?;
    let barn = open(&sandbox, "ana", "Barn")?;
    let sweep = open_child(&sandbox, "ana", &orchard, "Sweep leaves")?;
    let old = open(&sandbox, "ana", "Old chore")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &old, "--abandoned", "--reason", "Not needed"],
    )?;
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &["move", &old, "--to", &orchard, "--reason", "It is closed"],
    )?;
    assert!(out.stderr.contains("kioku reopen"), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &[
            "move",
            &sweep,
            "--to",
            &old,
            "--reason",
            "The parent is closed",
        ],
    )?;
    assert!(out.stderr.contains("closed"), "{out:?}");
    assert!(out.stderr.contains(&old), "{out:?}");
    let twin = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &barn,
            "--new",
            "--why",
            "x",
            "--",
            "sweep  LEAVES",
        ],
    )?;
    let twin = tasks::opened_id(&twin);
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &[
            "move",
            &sweep,
            "--to",
            &barn,
            "--reason",
            "A twin lives there",
        ],
    )?;
    assert!(out.stderr.contains("already alive"), "{out:?}");
    assert!(out.stderr.contains(&twin), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &[
            "move",
            "home-zzzz",
            "--to",
            &orchard,
            "--reason",
            "No such task",
        ],
    )?;
    assert!(out.stderr.contains("home-zzzz"), "{out:?}");
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &[
            "move",
            &sweep,
            "--to",
            "home-zzzz",
            "--reason",
            "No such parent",
        ],
    )?;
    assert!(out.stderr.contains("home-zzzz"), "{out:?}");
    Ok(())
}

// the one who holds a task moves it and it stays hers and in the same state; the parent can be a task that another
// agent holds, as a child can be opened under it.
#[test]
fn the_holder_moves_its_task_and_the_parent_may_be_held_by_another() -> TestResult {
    let (sandbox, _) = ready()?;
    let orchard = open(&sandbox, "ana", "Orchard")?;
    let barn = open(&sandbox, "ana", "Barn")?;
    let prune = open_child(&sandbox, "ana", &orchard, "Prune trees")?;
    take(&sandbox, "ana", &prune)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &prune,
            "--to",
            &barn,
            "--reason",
            "The holder moves it",
        ],
    )?;
    assert_eq!(tasks::state(&sandbox, &prune)?, "active ana");
    take(&sandbox, "bo", &barn)?;
    let loose = open(&sandbox, "ana", "Loose task")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &loose,
            "--to",
            &barn,
            "--reason",
            "Under a task of Bo",
        ],
    )?;
    assert_eq!(mother_of(&sandbox, &loose)?, barn);
    Ok(())
}
