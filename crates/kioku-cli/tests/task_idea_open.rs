//! `kioku open --idea`: an idea is written down in passing, is born parked with the note idea, is held by the one who
//! wrote it, hangs from the parent of the ideas of its drawer, and does not mix with what a task is made of.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ideas::{first_line, idea};
use tasks::{count, open, ready, run, said, snapshot, state, take, text};

// the answer is one exact line; the idea is parked, held by who wrote it, with the note idea, its reason is the
// text unless one is given, and what the writer already held is still in progress.
#[test]
fn an_idea_is_born_parked_with_its_note_and_held_by_who_wrote_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open(&sandbox, "ana", "Fix the roof")?;
    take(&sandbox, "ana", &roof)?;
    let out = said(&sandbox, "ana", 0, &["open", "--idea", "Try a quieter fan"])?;
    let id = tasks::opened_id(&out);
    assert_eq!(
        out.stdout,
        format!("opened {id} | drawer home | parked | idea\n")
    );
    assert_eq!(state(&sandbox, &id)?, "parked ana");
    assert_eq!(state(&sandbox, &roof)?, "active ana");
    let row = text(
        &sandbox,
        &format!(
            "SELECT idea || '|' || title || '|' || why || '|' || created_by FROM task WHERE id = '{id}'"
        ),
    )?;
    assert_eq!(row, "1|Try a quieter fan|Try a quieter fan|ana");
    let note = text(
        &sandbox,
        &format!("SELECT text || '|' || author FROM task_note WHERE task = '{id}' AND parking = 1"),
    )?;
    assert_eq!(note, "idea|ana");
    let why = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--idea",
            "Add a lock to the shed",
            "--why",
            "Thieves came last week",
        ],
    )?;
    let with_why = tasks::opened_id(&why);
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT why FROM task WHERE id = '{with_why}'")
        )?,
        "Thieves came last week"
    );
    // the card and the history tell it like the ones of any task
    let card = said(&sandbox, "bo", 0, &["show", &id])?;
    assert!(card.stdout.contains("state: parked"), "{card:?}");
    assert!(card.stdout.contains("held by: ana"), "{card:?}");
    assert!(card.stdout.contains("idea"), "{card:?}");
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    for part in ["| ana | opened", "| ana | taken", "| ana | parked | idea"] {
        assert!(history.stdout.contains(part), "{part}: {history:?}");
    }
    let actions = text(
        &sandbox,
        &format!(
            "SELECT group_concat(action, ',') FROM (SELECT action FROM event WHERE task = '{id}' ORDER BY id)"
        ),
    )?;
    assert_eq!(actions, "opened,taken,parked");
    Ok(())
}

// the parent of the ideas is made the first time, is open and held by nobody, serves every agent, and each drawer
// has its own; the drawer is told as for any task.
#[test]
fn the_parent_of_the_ideas_is_made_once_for_each_drawer() -> TestResult {
    let (sandbox, app) = ready()?;
    let first = idea(&sandbox, "ana", "Try a quieter fan")?;
    let second = idea(&sandbox, "bo", "Plant a pear tree")?;
    let parent = text(
        &sandbox,
        &format!("SELECT parent FROM task WHERE id = '{first}'"),
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{second}'")
        )?,
        parent
    );
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT title || '|' || state || '|' || coalesce(holder, '-') || '|' || drawer || '|' || idea FROM task WHERE id = '{parent}'"
            )
        )?,
        "Ideas of home|open|-|home|2"
    );
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE idea = 2")?,
        1
    );
    // another drawer, from its folder and from outside with --drawer
    let made = sandbox
        .kioku(&["open", "--idea", "Cache the build"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let in_app = tasks::opened_id(&made);
    assert!(in_app.starts_with("app-"), "{made:?}");
    assert_eq!(
        first_line(&made),
        format!("opened {in_app} | drawer app | parked | idea")
    );
    let named = sandbox
        .kioku(&["open", "--drawer", "app", "--idea", "Mirror the docs"])
        .agent("bo")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(named.code, 0, "{named:?}");
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(title) FROM (SELECT title FROM task WHERE idea = 2 ORDER BY title)"
        )?,
        "Ideas of app,Ideas of home"
    );
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(DISTINCT parent) FROM task WHERE idea = 1 AND drawer = 'app'"
        )?,
        1
    );
    Ok(())
}

// three agents that write the first idea of a drawer at the same time leave one parent and three ideas.
#[test]
fn three_that_write_the_first_idea_at_once_leave_one_parent() -> TestResult {
    let (sandbox, _) = ready()?;
    let outs: Vec<harness::Out> = std::thread::scope(|scope| {
        ["ana", "bo", "kai"]
            .map(|agent| {
                let sandbox = &sandbox;
                scope.spawn(move || {
                    run(
                        sandbox,
                        agent,
                        &[
                            "open",
                            "--drawer",
                            "app",
                            "--idea",
                            &format!("A first thought from {agent}"),
                        ],
                    )
                    .ok()
                })
            })
            .into_iter()
            .filter_map(|handle| handle.join().ok().flatten())
            .collect()
    });
    assert_eq!(outs.len(), 3);
    for out in &outs {
        assert_eq!(out.code, 0, "{out:?}");
        assert!(!out.all().contains("constraint"), "{out:?}");
    }
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM task WHERE title = 'Ideas of app'"
        )?,
        1
    );
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE idea = 1")?,
        3
    );
    Ok(())
}

// a task that is called like the parent of the ideas is a task, whether it is opened before the parent exists or
// after, and an idea is never hung from a task that only has its name.
#[test]
fn a_task_with_the_name_of_the_parent_is_not_the_parent() -> TestResult {
    let (sandbox, app) = ready()?;
    let before = open(&sandbox, "ana", "Ideas of home")?;
    let first = idea(&sandbox, "ana", "Try a quieter fan")?;
    let parent = text(
        &sandbox,
        &format!("SELECT parent FROM task WHERE id = '{first}'"),
    )?;
    assert_ne!(parent, before);
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM task WHERE title = 'Ideas of home'"
        )?,
        2
    );
    // the other way: the parent exists and a task is opened with its name
    let made = sandbox
        .kioku(&["open", "--idea", "Cache the build"])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(made.code, 0, "{made:?}");
    let named = sandbox
        .kioku(&["open", "--why", "x", "ideas OF app"])
        .agent("bo")
        .dir(&app)
        .run()?;
    assert_eq!(named.code, 0, "{named:?}");
    let after = tasks::opened_id(&named);
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM task WHERE parent = '{after}'")
        )?,
        0
    );
    let next = sandbox
        .kioku(&["open", "--idea", "Mirror the docs"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let next_parent = text(
        &sandbox,
        &format!(
            "SELECT parent FROM task WHERE id = '{}'",
            tasks::opened_id(&next)
        ),
    )?;
    assert_ne!(next_parent, after);
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM task WHERE idea = 2 AND drawer = 'app'"
        )?,
        1
    );
    Ok(())
}

// the same idea (the same words, in the same drawer) is not alive twice, and the refusal names the one that is;
// an idea that is only alike, the same idea once the first is closed, an idea with the words of a task and a task
// with the words of an idea go through.
#[test]
fn the_same_idea_is_not_written_twice() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = idea(&sandbox, "ana", "Try a quieter fan")?;
    let before = snapshot(&sandbox)?;
    for text in [
        "try a QUIETER   fan",
        "Fan, a quieter: try",
        "Try a quieter fan",
    ] {
        for agent in ["ana", "bo"] {
            let refused = said(&sandbox, agent, 1, &["open", "--idea", text])?;
            assert!(
                refused.stderr.contains("same") && refused.stderr.contains(&first),
                "{refused:?}"
            );
        }
    }
    assert_eq!(snapshot(&sandbox)?, before);
    idea(&sandbox, "ana", "Try a much quieter fan")?;
    idea(&sandbox, "bo", "Try a quieter fan, in the loft")?;
    // the same idea in another drawer
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--drawer", "app", "--idea", "Try a quieter fan"],
    )?;
    // closed, it no longer counts
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &first,
            "--abandoned",
            "--reason",
            "Too noisy to try",
        ],
    )?;
    idea(&sandbox, "ana", "Try a quieter fan")?;
    // a task and an idea with the same words do not stop each other
    open(&sandbox, "bo", "Plant a pear tree")?;
    idea(&sandbox, "bo", "plant a pear tree")?;
    open(&sandbox, "bo", "Add a lock to the shed")?;
    idea(&sandbox, "ana", "Add a lock to the shed")?;
    open(&sandbox, "ana", "try a quieter fan")?;
    Ok(())
}

// an idea does not mix with a parent, a debt, a title, a second idea, a blank text or the options of the door of
// the tasks; the refusal is a usage error that names --idea, and writes nothing, not even the parent of the ideas.
#[test]
fn an_idea_does_not_mix_with_what_a_task_is_made_of() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Mend the gate")?;
    let work = work.as_str();
    let before = snapshot(&sandbox)?;
    let bad: [&[&str]; 11] = [
        &["open", "--idea", "Another thought", "--parent", work],
        &[
            "open",
            "--idea",
            "Another thought",
            "--parent",
            work,
            "--debt",
        ],
        &["open", "--idea", "Another thought", "--debt"],
        &["open", "--idea", "Another thought", "--new"],
        &["open", "--idea", "Another thought", "A title of a task"],
        &["open", "--idea", "Another thought", "--idea", "And another"],
        &["open", "--idea", "   "],
        &["open", "--idea", ""],
        &["open", "--idea", "Another thought", "--why", "  "],
        &["open", "--why", "A reason with no title"],
        &["open"],
    ];
    for args in bad {
        let out = said(&sandbox, "ana", 2, args)?;
        assert!(out.stderr.contains("--idea"), "{args:?}: {out:?}");
    }
    let long = "x".repeat(1_001);
    said(&sandbox, "ana", 2, &["open", "--idea", &long])?;
    assert_eq!(snapshot(&sandbox)?, before);
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE idea <> 0")?,
        0
    );
    // the option that tells the drawer still goes with an idea, and the other commands do not learn the option
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--drawer", "app", "--idea", "Cache the build"],
    )?;
    let listing = said(&sandbox, "ana", 2, &["list", "--idea", "x"])?;
    assert!(listing.stderr.contains("--idea"), "{listing:?}");
    Ok(())
}

// who may write an idea is who may open a task: nobody without an agent, no worker, no agent tied to other
// drawers, nobody in the personal drawer without its permission; a drawer that does not exist or a folder that is
// no drawer is told; a refusal leaves no parent behind.
#[test]
fn who_may_write_an_idea_is_who_may_open_a_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let tied = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    let none = sandbox.kioku(&["open", "--idea", "By nobody"]).run()?;
    assert_eq!(none.code, 2, "{none:?}");
    assert!(none.stderr.contains("KIOKU_AGENT"), "{none:?}");
    let worker = said(&sandbox, "wil", 1, &["open", "--idea", "By a worker"])?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let in_home = said(
        &sandbox,
        "tia",
        1,
        &["open", "--idea", "Tied agent in home"],
    )?;
    assert!(in_home.stderr.contains("tied"), "{in_home:?}");
    let personal = said(
        &sandbox,
        "bo",
        1,
        &[
            "open",
            "--drawer",
            "personal",
            "--idea",
            "A private thought",
        ],
    )?;
    assert!(personal.stderr.contains("personal"), "{personal:?}");
    let nowhere = said(
        &sandbox,
        "ana",
        1,
        &["open", "--drawer", "nowhere", "--idea", "Into the void"],
    )?;
    assert!(nowhere.stderr.contains("nowhere"), "{nowhere:?}");
    let outside = sandbox
        .kioku(&["open", "--idea", "From a folder with no drawer"])
        .agent("ana")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    assert!(outside.stderr.contains("--drawer"), "{outside:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 0);
    // and who may, does
    said(
        &sandbox,
        "kai",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--idea",
            "A private thought",
        ],
    )?;
    let made = sandbox
        .kioku(&["open", "--idea", "Tied agent in app"])
        .agent("tia")
        .dir(&sandbox.house().join("projects").join("app"))
        .run()?;
    assert_eq!(made.code, 0, "{made:?}");
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(title) FROM (SELECT title FROM task WHERE idea = 2 ORDER BY title)"
        )?,
        "Ideas of app,Ideas of personal"
    );
    Ok(())
}
