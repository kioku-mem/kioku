//! Moving a task under a parent of another drawer: the task stays in its drawer, the answer names both drawers, what
//! an agent tied to some drawers does not see is neither shown nor counted, and the personal drawer is not mixed.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use placing::{open_in, rejected, save_in};
use tasks::{open, open_child, opened_id, ready, run, said, text};

fn place(sandbox: &harness::Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT drawer || ' ' || coalesce(parent, '-') FROM task WHERE id = '{id}'"),
    )
}

// a task hangs from a parent of another drawer and stays in its own: so do its children and its memories; the
// answer names the two drawers, and listing a drawer shows the tasks of that drawer wherever they hang from.
#[test]
fn a_task_hangs_from_a_parent_of_another_drawer_and_stays_in_its_own() -> TestResult {
    let (sandbox, _) = ready()?;
    let house = open(&sandbox, "ana", "Home mother")?;
    let release = open_in(&sandbox, "ana", "app", "Release")?;
    let tests = open_child(&sandbox, "ana", &release, "Run the tests")?;
    save_in(&sandbox, "ana", &release, "Where")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &release,
            "--to",
            &house,
            "--reason",
            "Part of the house work",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(
            format!("moved {release} | from none to {house} | across drawers app to home").as_str()
        )
    );
    assert_eq!(place(&sandbox, &release)?, format!("app {house}"));
    assert_eq!(place(&sandbox, &tests)?, format!("app {release}"));
    assert_eq!(
        text(&sandbox, "SELECT drawer FROM memory WHERE task IS NOT NULL")?,
        "app"
    );
    let card = said(&sandbox, "bo", 0, &["show", &house])?;
    assert!(
        card.stdout
            .contains(&format!("child {release} | open | Release\n")),
        "{card:?}"
    );
    let card = said(&sandbox, "bo", 0, &["show", &release])?;
    assert!(
        card.stdout
            .contains(&format!("parent: {house} | Home mother\n")),
        "{card:?}"
    );
    let app = said(&sandbox, "bo", 0, &["list", "--drawer", "app"])?;
    assert!(
        app.stdout.contains(&format!("{release} | open | Release")),
        "{app:?}"
    );
    let home = said(&sandbox, "bo", 0, &["list", "--drawer", "home"])?;
    assert!(!home.stdout.contains(&release), "{home:?}");
    // a child opened under either one is born in the drawer of its own parent
    let under_house = open_child(&sandbox, "ana", &house, "Under the house")?;
    let under_release = open_child(&sandbox, "ana", &release, "Under the release")?;
    assert_eq!(place(&sandbox, &under_house)?, format!("home {house}"));
    assert_eq!(place(&sandbox, &under_release)?, format!("app {release}"));
    // back under a parent of its own drawer it no longer crosses
    let other = open_in(&sandbox, "ana", "app", "App mother")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &release,
            "--to",
            &other,
            "--reason",
            "Back in its drawer",
        ],
    )?;
    assert!(!out.stdout.contains("across"), "{out:?}");
    // a task of the house hangs from a parent of the app
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &house,
            "--to",
            &other,
            "--reason",
            "Belongs to the app",
        ],
    )?;
    assert!(
        out.stdout.contains("| across drawers home to app\n"),
        "{out:?}"
    );
    Ok(())
}

// an agent tied to some drawers sees the children of a parent only in its drawers: the others are neither shown nor
// counted, and the card of the parent carries no title of them.
#[test]
fn what_an_agent_tied_to_a_drawer_does_not_see_is_neither_shown_nor_counted() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let mother = open_in(&sandbox, "ana", "app", "App mother")?;
    let own = open_child(&sandbox, "ana", &mother, "App child")?;
    let mut hidden = Vec::new();
    for word in [
        "alder", "basil", "clove", "dill", "elder", "fennel", "ginger", "hazel", "ivy", "juniper",
        "kale",
    ] {
        let id = open(&sandbox, "ana", &format!("Secret {word}"))?;
        said(
            &sandbox,
            "ana",
            0,
            &[
                "move",
                &id,
                "--to",
                &mother,
                "--reason",
                "Under the app mother",
            ],
        )?;
        hidden.push(id);
    }
    let full = said(&sandbox, "ana", 0, &["show", &mother])?;
    assert_eq!(
        full.stdout
            .lines()
            .filter(|line| line.starts_with("child "))
            .count(),
        10,
        "{full:?}"
    );
    assert!(full.stdout.contains("2 more live children\n"), "{full:?}");
    let tied = said(&sandbox, "tia", 0, &["show", &mother])?;
    let children: Vec<&str> = tied
        .stdout
        .lines()
        .filter(|line| line.starts_with("child "))
        .collect();
    assert_eq!(children, vec![format!("child {own} | open | App child")]);
    assert!(!tied.stdout.contains("more live children"), "{tied:?}");
    assert!(!tied.stdout.contains("Secret"), "{tied:?}");
    // the tied agent neither moves to a parent it does not see nor moves what it does not see, and no title comes out
    let own_task = open_in(&sandbox, "tia", "app", "Tied task")?;
    let house = open(&sandbox, "ana", "Home mother")?;
    for (task, to) in [
        (&own_task, &house),
        (&house, &own_task),
        (&hidden[0], &own_task),
    ] {
        let out = rejected(
            &sandbox,
            "tia",
            1,
            &["move", task, "--to", to, "--reason", "Out of my drawers"],
        )?;
        assert!(!out.all().contains("Home mother"), "{out:?}");
        assert!(!out.all().contains("Secret"), "{out:?}");
    }
    said(
        &sandbox,
        "tia",
        0,
        &[
            "move",
            &own_task,
            "--to",
            &mother,
            "--reason",
            "Inside my drawer",
        ],
    )?;
    Ok(())
}

// the personal drawer is not mixed with the rest, in either direction, whoever asks; inside it only those who may
// write there move a task.
#[test]
fn the_personal_drawer_is_not_mixed_with_the_others() -> TestResult {
    let (sandbox, _) = ready()?;
    let chore = open_in(&sandbox, "kai", "personal", "Private chore")?;
    let errand = open_in(&sandbox, "kai", "personal", "Private errand")?;
    let house = open(&sandbox, "kai", "Home mother")?;
    for (agent, task, to) in [
        ("kai", &chore, &house),
        ("kai", &house, &errand),
        ("pat", &chore, &house),
    ] {
        let out = rejected(
            &sandbox,
            agent,
            1,
            &["move", task, "--to", to, "--reason", "Mixing"],
        )?;
        assert!(out.stderr.contains("personal"), "{out:?}");
    }
    let out = rejected(
        &sandbox,
        "bo",
        1,
        &["move", &chore, "--to", &errand, "--reason", "No permission"],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    let out = run(
        &sandbox,
        "kai",
        &["move", &chore, "--to", &errand, "--reason", "Tidy up"],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.stdout.contains("across"), "{out:?}");
    Ok(())
}

/// Opens a step of a work as `ana`: a task with a done-when, in `drawer`, under `parent` when it has one.
fn step(
    sandbox: &harness::Sandbox,
    drawer: &str,
    parent: Option<&str>,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut args = vec![
        "open",
        "--drawer",
        drawer,
        "--why",
        "A step",
        "--done-when",
        "It is done",
    ];
    if let Some(parent) = parent {
        args.extend(["--parent", parent]);
    }
    args.extend(["--", title]);
    let out = said(sandbox, "ana", 0, &args)?;
    Ok(opened_id(&out))
}

// the closed steps of a work follow the rule of its live children: an agent tied to some drawers sees only the steps of
// its drawers, and the steps of other drawers are neither named nor counted, in a live work and in a closed one.
#[test]
fn the_closed_steps_an_agent_tied_to_a_drawer_does_not_see_are_neither_named_nor_counted()
-> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let mother = open_in(&sandbox, "ana", "app", "App work")?;
    let seen = step(&sandbox, "app", Some(&mother), "Seen step")?;
    let hidden = step(&sandbox, "home", None, "Secret step")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &hidden,
            "--to",
            &mother,
            "--reason",
            "A step of the app work",
        ],
    )?;
    for id in [&seen, &hidden] {
        said(
            &sandbox,
            "ana",
            0,
            &["close", id, "--abandoned", "--reason", "Not needed"],
        )?;
    }
    let all = said(&sandbox, "ana", 0, &["show", &mother])?;
    assert!(
        all.stdout.contains("Seen step") && all.stdout.contains("Secret step"),
        "{all:?}"
    );
    let tied = said(&sandbox, "tia", 0, &["show", &mother])?;
    assert!(tied.stdout.contains("Seen step"), "{tied:?}");
    assert!(!tied.stdout.contains("Secret"), "{tied:?}");
    assert!(!tied.stdout.contains("more closed steps"), "{tied:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["close", &mother, "--abandoned", "--reason", "Not needed"],
    )?;
    let folded = said(&sandbox, "ana", 0, &["show", &mother])?;
    assert!(
        folded.stdout.contains(&format!(
            "2 closed steps (see them with: kioku show {mother} --all)"
        )),
        "{folded:?}"
    );
    let tied = said(&sandbox, "tia", 0, &["show", &mother])?;
    assert!(
        tied.stdout.contains(&format!(
            "1 closed step (see it with: kioku show {mother} --all)"
        )),
        "{tied:?}"
    );
    let tied = said(&sandbox, "tia", 0, &["show", &mother, "--all"])?;
    assert!(tied.stdout.contains("Seen step"), "{tied:?}");
    assert!(!tied.stdout.contains("Secret"), "{tied:?}");
    Ok(())
}
