//! `kioku open`: a task is born open with its reason and an id of its drawer; a child lives in the drawer of its
//! parent; a debt is a child; and who may open.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, open, opened_id, ready, run, text};

fn has_the_form_of_an_id(id: &str, drawer: &str) -> bool {
    id.strip_prefix(&format!("{drawer}-")).is_some_and(|rest| {
        rest.len() == 4
            && rest
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

// a task is born open, with nobody holding it, the reason it was given and the one who opened it; the answer is one
// line; it leaves its event.
#[test]
fn a_task_is_born_open_and_the_answer_is_one_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let before = count(&sandbox, "SELECT count(*) FROM event")?;
    let out = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--why",
            "The printer must work on Monday",
            "Fix the printer",
        ],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    let id = opened_id(&out);
    assert!(has_the_form_of_an_id(&id, "home"), "{out:?}");
    assert_eq!(out.stdout, format!("opened {id} | drawer home | open\n"));
    let row = text(
        &sandbox,
        &format!(
            "SELECT state || '|' || coalesce(holder, '-') || '|' || created_by || '|' || why || '|' || debt || '|' || title FROM task WHERE id = '{id}'"
        ),
    )?;
    assert_eq!(
        row,
        "open|-|ana|The printer must work on Monday|0|Fix the printer"
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM event")?, before + 1);
    let uid = text(&sandbox, &format!("SELECT uid FROM task WHERE id = '{id}'"))?;
    assert!(
        uid.ends_with(&format!("-{id}")) && uid.len() == 32 + 1 + id.len(),
        "{uid}"
    );
    Ok(())
}

// a task needs its reason and its title, and a reason that is blank is no reason.
#[test]
fn a_task_needs_its_reason_and_its_title() -> TestResult {
    let (sandbox, _) = ready()?;
    for args in [
        &["open", "No reason given"][..],
        &["open", "--why", "   ", "Blank reason"][..],
        &["open", "--why", "", "Empty reason"][..],
    ] {
        let out = run(&sandbox, "ana", args)?;
        assert_eq!(out.code, 2, "{out:?}");
        assert!(out.stderr.contains("--why"), "{out:?}");
    }
    let untitled = run(&sandbox, "ana", &["open", "--why", "x", "  "])?;
    assert_eq!(untitled.code, 2, "{untitled:?}");
    let none = run(&sandbox, "ana", &["open", "--why", "x"])?;
    assert_eq!(none.code, 2, "{none:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 0);
    Ok(())
}

// the drawer is the one of the folder where the program runs, or the one asked for; never a guess.
#[test]
fn the_drawer_is_the_folder_or_the_one_asked_for() -> TestResult {
    let (sandbox, app) = ready()?;
    let from_app = sandbox
        .kioku(&["open", "--why", "It is slow", "Speed up the app"])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(from_app.code, 0, "{from_app:?}");
    let id = opened_id(&from_app);
    assert!(has_the_form_of_an_id(&id, "app"), "{from_app:?}");
    assert!(from_app.stdout.contains("| drawer app |"), "{from_app:?}");
    let outside = sandbox
        .kioku(&["open", "--why", "x", "From nowhere"])
        .agent("ana")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    assert!(outside.stderr.contains("--drawer"), "{outside:?}");
    let named = sandbox
        .kioku(&[
            "open",
            "--drawer",
            "app",
            "--why",
            "x",
            "From outside with the drawer",
        ])
        .agent("ana")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(named.code, 0, "{named:?}");
    assert!(opened_id(&named).starts_with("app-"), "{named:?}");
    let unknown = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--drawer",
            "nowhere",
            "--why",
            "x",
            "Unknown drawer",
        ],
    )?;
    assert_eq!(unknown.code, 1, "{unknown:?}");
    assert!(unknown.stderr.contains("nowhere"), "{unknown:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 2);
    Ok(())
}

// a child is born in the drawer of its parent wherever it is opened from; the line says whose child it is; a
// debt is a child, and says so.
#[test]
fn a_child_lives_in_the_drawer_of_its_parent_and_a_debt_is_a_child() -> TestResult {
    let (sandbox, app) = ready()?;
    let parent = open(&sandbox, "ana", "Write the report")?;
    let child = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--parent",
            &parent,
            "--why",
            "It ran out",
            "Buy the toner",
        ],
    )?;
    assert_eq!(child.code, 0, "{child:?}");
    assert_eq!(
        child.stdout,
        format!(
            "opened {} | drawer home | open | child of {parent}\n",
            opened_id(&child)
        )
    );
    let elsewhere = sandbox
        .kioku(&[
            "open",
            "--parent",
            &parent,
            "--why",
            "x",
            "A child opened from another folder",
        ])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(elsewhere.code, 0, "{elsewhere:?}");
    assert!(opened_id(&elsewhere).starts_with("home-"), "{elsewhere:?}");
    let conflict = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--parent",
            &parent,
            "--drawer",
            "app",
            "--why",
            "x",
            "A child in another drawer",
        ],
    )?;
    assert_eq!(conflict.code, 1, "{conflict:?}");
    assert!(
        conflict.stderr.contains("--drawer") && conflict.stderr.contains(&parent),
        "{conflict:?}"
    );
    let owed = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--parent",
            &parent,
            "--debt",
            "--why",
            "The test was skipped",
            "Write the missing test",
        ],
    )?;
    assert_eq!(owed.code, 0, "{owed:?}");
    assert!(owed.stdout.contains("| debt | child of "), "{owed:?}");
    let flags = text(
        &sandbox,
        &format!(
            "SELECT debt || '|' || parent FROM task WHERE id = '{}'",
            opened_id(&owed)
        ),
    )?;
    assert_eq!(flags, format!("1|{parent}"));
    Ok(())
}

// a debt with no parent says which two flags go together, and a parent that does not exist says its id.
#[test]
fn a_debt_asks_for_its_parent_and_a_parent_has_to_exist() -> TestResult {
    let (sandbox, _) = ready()?;
    let orphan = run(
        &sandbox,
        "ana",
        &["open", "--debt", "--why", "x", "A debt with no parent"],
    )?;
    assert_eq!(orphan.code, 2, "{orphan:?}");
    assert!(
        orphan.stderr.contains("--debt") && orphan.stderr.contains("--parent"),
        "{orphan:?}"
    );
    assert!(!orphan.all().contains("constraint"), "{orphan:?}");
    let missing = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--parent",
            "home-zzzz",
            "--why",
            "x",
            "Child of nothing",
        ],
    )?;
    assert_eq!(missing.code, 1, "{missing:?}");
    assert!(
        missing.stderr.contains("home-zzzz") && missing.stderr.contains("--parent"),
        "{missing:?}"
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 0);
    Ok(())
}

// any agent opens in the drawers where it can write; a worker opens nothing and is told to jot; the personal
// drawer is for the owner and the agents the owner allowed; nobody opens without saying who.
#[test]
fn who_may_open() -> TestResult {
    let (sandbox, _) = ready()?;
    let worker = run(
        &sandbox,
        "wil",
        &["open", "--why", "x", "A task by a worker"],
    )?;
    assert_eq!(worker.code, 1, "{worker:?}");
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let denied = run(
        &sandbox,
        "bo",
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "x",
            "A private task",
        ],
    )?;
    assert_eq!(denied.code, 1, "{denied:?}");
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    for agent in ["pat", "kai"] {
        let allowed = run(
            &sandbox,
            agent,
            &[
                "open",
                "--drawer",
                "personal",
                "--why",
                "x",
                if agent == "pat" {
                    "Declare the yearly taxes"
                } else {
                    "Write the evening diary"
                },
            ],
        )?;
        assert_eq!(allowed.code, 0, "{allowed:?}");
        assert!(opened_id(&allowed).starts_with("personal-"), "{allowed:?}");
    }
    let for_another = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--for",
            "pat",
            "--why",
            "x",
            "In the name of another",
        ],
    )?;
    assert_eq!(for_another.code, 1, "{for_another:?}");
    assert!(for_another.stderr.contains("owner"), "{for_another:?}");
    let nameless = sandbox
        .kioku(&["open", "--why", "x", "Nameless caller"])
        .run()?;
    assert_eq!(nameless.code, 2, "{nameless:?}");
    assert!(nameless.stderr.contains("KIOKU_AGENT"), "{nameless:?}");
    let stranger = run(&sandbox, "nobody", &["open", "--why", "x", "A stranger"])?;
    assert_eq!(stranger.code, 1, "{stranger:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 2);
    Ok(())
}
