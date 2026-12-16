//! `kioku save --task`: a memory lives in its task, takes the drawer of the task, says so everywhere it shows, and
//! stays in the task when it is replaced.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, open, opened_id, ready, run, said, said_past_the_door, snapshot, take, text};

// a memory saved in a task falls in the drawer of the task, wherever it is saved from, and the answer says the
// task where a loose memory says `loose`.
#[test]
fn a_memory_saved_in_a_task_takes_its_drawer_and_says_its_task() -> TestResult {
    let (sandbox, app) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    // held, so that each answer is the one line of the saving
    said(&sandbox, "ana", 0, &["take", &fence])?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "Primer",
            "Two coats first",
        ],
    )?;
    assert_eq!(
        out.stdout,
        format!(
            "saved #1 | drawer home | task {fence} | kind lesson\nnames: none of its words is a thing of home\n"
        )
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT task || '|' || drawer FROM memory WHERE id = 1"
        )?,
        format!("{fence}|home")
    );
    let from_app = sandbox
        .kioku(&[
            "save", "--task", &fence, "--kind", "decision", "Colour", "Green",
        ])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(
        from_app.stdout,
        format!(
            "saved #2 | drawer home | task {fence} | kind decision\nnames: none of its words is a thing of home\n"
        )
    );
    let from_outside = sandbox
        .kioku(&[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "Brushes",
            "Wash them",
        ])
        .agent("ana")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(from_outside.code, 0, "{from_outside:?}");
    let engine = sandbox
        .kioku(&["open", "--why", "It does not start", "Tune the engine"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let engine = opened_id(&engine);
    let in_app = said(
        &sandbox,
        "ana",
        0,
        &[
            "save", "--task", &engine, "--kind", "lesson", "Plugs", "Worn out",
        ],
    )?;
    assert!(
        in_app
            .stdout
            .starts_with("saved #4 | drawer app | task app-"),
        "{in_app:?}"
    );
    let loose = said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "Loose", "No task"],
    )?;
    assert_eq!(
        loose.stdout,
        "saved #5 | drawer home | loose | kind lesson\nnames: none of its words is a thing of home\n"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT coalesce(task, '-') FROM memory WHERE id = 5"
        )?,
        "-"
    );
    Ok(())
}

// a drawer that is not the drawer of the task is refused with the task and its drawer; the same drawer enters; a
// task that is not there is refused with its id; a refusal writes nothing.
#[test]
fn a_task_decides_the_drawer_and_must_exist() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let before = snapshot(&sandbox)?;
    let memories = count(&sandbox, "SELECT count(*) FROM memory")?;
    let wrong = said(
        &sandbox,
        "ana",
        1,
        &[
            "save",
            "--task",
            &fence,
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "Elsewhere",
            "Body",
        ],
    )?;
    assert!(
        wrong.stderr.contains(&fence) && wrong.stderr.contains("home"),
        "{wrong:?}"
    );
    let same = said(
        &sandbox,
        "ana",
        0,
        &[
            "save", "--task", &fence, "--drawer", "home", "--kind", "lesson", "Same", "Body",
        ],
    )?;
    assert!(
        same.stdout.starts_with("saved #1 | drawer home | task "),
        "{same:?}"
    );
    let missing = said(
        &sandbox,
        "ana",
        1,
        &[
            "save",
            "--task",
            "home-zzzz",
            "--kind",
            "lesson",
            "Nowhere",
            "Body",
        ],
    )?;
    assert!(missing.stderr.contains("home-zzzz"), "{missing:?}");
    let unknown = said(
        &sandbox,
        "ana",
        1,
        &[
            "save", "--task", &fence, "--drawer", "nowhere", "--kind", "lesson", "T", "Body",
        ],
    )?;
    assert!(unknown.stderr.contains("nowhere"), "{unknown:?}");
    assert_eq!(snapshot(&sandbox)?, before);
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM memory")?,
        memories + 1
    );
    let closed = open(&sandbox, "ana", "Sweep the attic")?;
    take(&sandbox, "ana", &closed)?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &closed, "--abandoned", "--reason", "Not needed"],
    )?;
    let late = said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &closed,
            "--kind",
            "lesson",
            "Late",
            "Said after closing",
        ],
    )?;
    assert!(late.stdout.contains(&format!("task {closed}")), "{late:?}");
    Ok(())
}

// who may save in a task is who may save in its drawer; the tied agent does not see a task of another drawer.
#[test]
fn who_may_save_in_a_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let worker = said(
        &sandbox,
        "wil",
        1,
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "By a worker",
            "Body",
        ],
    )?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let tied = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    let seen = said(
        &sandbox,
        "tia",
        1,
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "From a tied agent",
            "Body",
        ],
    )?;
    assert!(seen.stderr.contains(&fence), "{seen:?}");
    let private = run(
        &sandbox,
        "kai",
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "Private",
            "A private chore",
        ],
    )?;
    let chore = opened_id(&private);
    let denied = said(
        &sandbox,
        "bo",
        1,
        &[
            "save",
            "--task",
            &chore,
            "--kind",
            "lesson",
            "Not allowed",
            "Body",
        ],
    )?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    assert!(!denied.stderr.contains("--drawer"), "{denied:?}");
    let allowed = said(
        &sandbox,
        "kai",
        0,
        &[
            "save", "--task", &chore, "--kind", "lesson", "Allowed", "Body",
        ],
    )?;
    assert!(
        allowed
            .stdout
            .starts_with("saved #1 | drawer personal | task "),
        "{allowed:?}"
    );
    Ok(())
}

// the memory says its task when it is shown and when it is found; a loose memory says none.
#[test]
fn a_memory_says_its_task_when_it_is_shown_and_found() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "Primer",
            "Two coats of primer",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--kind",
            "lesson",
            "Loose",
            "A loose body about primer",
        ],
    )?;
    let shown = said(&sandbox, "bo", 0, &["show", "1"])?;
    assert!(
        shown
            .stdout
            .lines()
            .any(|line| line == format!("task: {fence}")),
        "{shown:?}"
    );
    let loose = said(&sandbox, "bo", 0, &["show", "2"])?;
    assert!(!loose.stdout.contains("task: "), "{loose:?}");
    let found = said(&sandbox, "bo", 0, &["search", "primer"])?;
    let header = |number: &str| {
        found
            .stdout
            .lines()
            .find(|line| line.starts_with(&format!("#{number} |")))
            .unwrap_or_default()
            .to_owned()
    };
    assert!(
        header("1").contains(&format!("| drawer home | task {fence} | Primer")),
        "{found:?}"
    );
    assert!(header("2").ends_with("| drawer home | Loose"), "{found:?}");
    Ok(())
}

// replacing a memory of a task leaves the new one in the task, also the copy made of another agent's memory, and a
// merge leaves it in the task of the first memory.
#[test]
fn replacing_keeps_the_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    for (task, title) in [(&fence, "Primer"), (&fence, "Brushes"), (&roof, "Tiles")] {
        said_past_the_door(
            &sandbox,
            "ana",
            &["save", "--task", task, "--kind", "lesson", title, "A body"],
        )?;
    }
    let own = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            "1",
            "--reason",
            "Three coats",
            "--",
            "Primer",
            "Three coats",
        ],
    )?;
    assert_eq!(
        own.stdout,
        format!(
            "saved #4 | drawer home | task {fence} | kind lesson | supersedes #1\nnames: none of its words is a thing of home\n"
        )
    );
    let other = said(
        &sandbox,
        "bo",
        0,
        &[
            "supersede",
            "2",
            "--reason",
            "Sooner",
            "--",
            "Brushes",
            "Within the hour",
        ],
    )?;
    assert!(
        other.stdout.contains(&format!("| task {fence} |")),
        "{other:?}"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE id > 4 AND task = '{fence}'")
        )?,
        2
    );
    let merged = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            "4",
            "--merge",
            "3",
            "--reason",
            "One note",
            "--",
            "Both",
            "In one",
        ],
    )?;
    assert!(
        merged.stdout.contains(&format!("| task {fence} |")),
        "{merged:?}"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(task) FROM memory WHERE title = 'Both'"
        )?,
        fence
    );
    let adopted = said(&sandbox, "bo", 0, &["adopt", "7"])?;
    assert!(
        adopted.stdout.contains(&format!("| task {fence} |")),
        "{adopted:?}"
    );
    Ok(())
}

// R55: a task runs from end to end with a memory saved in it.
#[test]
fn a_task_runs_from_end_to_end_with_a_memory_in_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    take(&sandbox, "ana", &fence)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "Primer",
            "Two coats first",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &fence, "Waiting for the paint"],
    )?;
    let list = said(&sandbox, "ana", 0, &["list"])?;
    assert!(list.stdout.contains("Waiting for the paint"), "{list:?}");
    take(&sandbox, "ana", &fence)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close", &fence, "--done", "--proof", "1", "--reason", "Painted",
        ],
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT state || ' ' || holder || ' ' || close_reason FROM task WHERE id = '{fence}'"
            )
        )?,
        "closed ana Painted"
    );
    Ok(())
}
