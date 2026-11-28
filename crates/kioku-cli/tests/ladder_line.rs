//! The ladder of a session: the work of the task where the session goes, with its why, the steps next to the task
//! with their state, the mark of where the session is, and the decisions of that line. It is small, it reads and it
//! writes nothing.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use ladder::{
    ask, decide, decision_numbers, lines, lines_with, open_as, open_plain, save_kind, show,
};
use sessions::{folder, names, rung, said_in};
use tasks::{ready, said, snapshot};

/// A work with three steps, the third with a part that has a part, and another work with a step.
struct Site {
    work: String,
    alpha: String,
    beta: String,
    gamma: String,
    delta: String,
    epsilon: String,
    decisions: Vec<i64>,
}

fn site(sandbox: &Sandbox) -> Result<Site, Box<dyn std::error::Error>> {
    let made = sessions::go(
        sandbox,
        Some("ana"),
        None,
        &[
            "open",
            "--why",
            "Make the site carry the brand",
            "--description",
            "Plan in docs/site.md",
            "--",
            "Site work",
        ],
    )?;
    assert_eq!(made.code, 0, "{made:?}");
    let work = tasks::opened_id(&made);
    let alpha = open_plain(sandbox, Some(&work), "Step alpha")?;
    let beta = open_plain(sandbox, Some(&work), "Step beta")?;
    let gamma = open_plain(sandbox, Some(&work), "Step gamma")?;
    let delta = open_plain(sandbox, Some(&gamma), "Part delta")?;
    let epsilon = open_plain(sandbox, Some(&delta), "Part epsilon")?;
    let other = open_plain(sandbox, None, "Ads work")?;
    let ads = open_plain(sandbox, Some(&other), "Ads step")?;
    // the texts share no words: the guard of saving stops a text that looks like another one of the house
    let mut decisions = vec![
        decide(
            sandbox,
            &work,
            "Chosen clear front page",
            "The clear page gives the brand character.",
        )?,
        decide(
            sandbox,
            &gamma,
            "Rejected black banner",
            "The client said no to it\nsecond line stays hidden",
        )?,
        decide(sandbox, &delta, "Child pick", "Settled down in delta")?,
        decide(
            sandbox,
            &epsilon,
            "Grandchild verdict",
            "Agreed below epsilon",
        )?,
    ];
    save_kind(
        sandbox,
        &gamma,
        "lesson",
        "Measured header height",
        "It is 130 px on a phone",
    )?;
    decide(sandbox, &beta, "Sibling pick", "Fixed over beta")?;
    decide(sandbox, &alpha, "Former ruling", "Reached upon alpha")?;
    decide(sandbox, &other, "Raise the bid", "Another work")?;
    decide(sandbox, &ads, "Ads step choice", "A step of another work")?;
    decisions.reverse();
    Ok(Site {
        work,
        alpha,
        beta,
        gamma,
        delta,
        epsilon,
        decisions,
    })
}

// the answer names the rung and the work, tells why the work exists, lists the steps of the mother of the rung with
// their state and who holds them, marks the rung once, and gives the decisions of the line: the rung, what is above
// it and what hangs from it, and not the ones of its siblings or of another work.
#[test]
fn the_line_of_the_rung_comes_with_its_work_its_steps_and_its_decisions() -> TestResult {
    let (sandbox, _) = ready()?;
    let site = site(&sandbox)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &site.alpha,
            "--abandoned",
            "--reason",
            "Not needed",
        ],
    )?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &site.gamma])?;
    let out = show(&sandbox, Some("s1"), None)?;
    let found = lines(&out);
    assert_eq!(
        found.first().copied(),
        Some(format!("ladder {} | work {} | session", site.gamma, site.work).as_str())
    );
    assert!(found.contains(&format!("work {} | Site work | open", site.work).as_str()));
    assert!(found.contains(&"  why: Make the site carry the brand"));
    assert!(found.contains(&"  description: Plan in docs/site.md"));
    assert!(found.contains(&format!("rungs of {} | Site work:", site.work).as_str()));
    assert!(
        found.contains(&format!("  {} | closed (abandoned) | Step alpha", site.alpha).as_str())
    );
    assert!(found.contains(&format!("  {} | open | Step beta", site.beta).as_str()));
    assert!(
        found.contains(
            &format!(
                "  {} | active | Step gamma | held by ana <- here",
                site.gamma
            )
            .as_str()
        )
    );
    assert_eq!(lines_with(&out, "<- here"), 1, "{out:?}");
    assert!(
        found
            .iter()
            .any(|line| line.starts_with("decisions") && line.ends_with(':'))
    );
    // the newest first
    assert_eq!(decision_numbers(&out), site.decisions, "{out:?}");
    assert_eq!(lines_with(&out, "second line stays hidden"), 0);
    for hidden in [
        "Sibling pick",
        "Former ruling",
        "Raise the bid",
        "Ads step choice",
        "Measured header height",
    ] {
        assert_eq!(lines_with(&out, hidden), 0, "{hidden}: {out:?}");
    }
    assert!(found.contains(&"    > The client said no to it"));
    assert!(
        found.contains(
            &format!("other memories in this line: 1 | kioku show {}", site.gamma).as_str()
        )
    );
    // it says how to change the ladder when the plan changes, and it is short
    let last = found.last().copied().unwrap_or_default();
    assert!(
        last.contains(&format!("kioku edit {}", site.gamma)),
        "{last}"
    );
    assert!(last.contains(&format!("kioku move {} --to <parent>", site.gamma)));
    assert!(last.contains("--abandoned"));
    assert!(found.len() < 40, "{out:?}");
    Ok(())
}

// the steps come in the order they were opened, closed ones included, and a rung that is the work is marked on its own
// line and lists its children.
#[test]
fn the_steps_are_in_the_order_they_were_opened_and_the_work_marks_itself() -> TestResult {
    let (sandbox, _) = ready()?;
    let site = site(&sandbox)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &site.alpha,
            "--abandoned",
            "--reason",
            "Not needed",
        ],
    )?;
    let out = show(&sandbox, None, Some(&site.work))?;
    let found = lines(&out);
    assert_eq!(
        found.first().copied(),
        Some(format!("ladder {} | work {} | given", site.work, site.work).as_str())
    );
    assert!(found.contains(&format!("work {} | Site work | open <- here", site.work).as_str()));
    let steps: Vec<&&str> = found
        .iter()
        .filter(|line| line.starts_with("  home-"))
        .collect();
    assert_eq!(steps.len(), 3, "{out:?}");
    assert!(steps[0].contains("closed (abandoned) | Step alpha"));
    assert!(steps[1].contains("open | Step beta"));
    assert!(steps[2].contains("open | Step gamma"));
    assert_eq!(lines_with(&out, "<- here"), 1);
    // the decisions of everything that hangs from the work, and not of another work
    assert_eq!(decision_numbers(&out).len(), 6, "{out:?}");
    assert_eq!(lines_with(&out, "Ads"), 0);
    Ok(())
}

// a task that is given marks that task, shows the decisions of its own line and does not move the rung of the session.
#[test]
fn a_given_task_marks_itself_and_leaves_the_rung_where_it_was() -> TestResult {
    let (sandbox, _) = ready()?;
    let site = site(&sandbox)?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &site.epsilon])?;
    let out = show(&sandbox, Some("s1"), Some(&site.beta))?;
    let found = lines(&out);
    assert_eq!(
        found.first().copied(),
        Some(format!("ladder {} | work {} | given", site.beta, site.work).as_str())
    );
    assert!(found.contains(&format!("  {} | open | Step beta <- here", site.beta).as_str()));
    assert_eq!(lines_with(&out, "<- here"), 1);
    assert_eq!(lines_with(&out, "Sibling pick"), 1);
    assert_eq!(lines_with(&out, "Grandchild verdict"), 0);
    assert_eq!(rung(&sandbox, "s1")?, site.epsilon);
    // a part that is deep inside shows its own mother, and the delta decisions that are above it
    let deep = show(&sandbox, Some("s1"), None)?;
    assert_eq!(
        lines_with(&deep, &format!("rungs of {} | Part delta:", site.delta)),
        1
    );
    assert_eq!(lines_with(&deep, "Child pick"), 1);
    Ok(())
}

// a task with no mother and no children is the work alone, marked, with no steps.
#[test]
fn a_lone_task_is_the_work_with_no_steps() -> TestResult {
    let (sandbox, _) = ready()?;
    let lone = open_as(&sandbox, "ana", None, "A lone why", "Lone task")?;
    let out = show(&sandbox, None, Some(&lone))?;
    let found = lines(&out);
    assert!(found.contains(&format!("work {lone} | Lone task | open <- here").as_str()));
    assert!(found.contains(&"  why: A lone why"));
    assert_eq!(lines_with(&out, "rungs of"), 0);
    assert_eq!(lines_with(&out, "description:"), 0);
    assert!(found.contains(&"decisions: none"));
    assert_eq!(lines_with(&out, "other memories"), 0);
    assert!(
        found
            .last()
            .is_some_and(|last| last.contains(&format!("kioku edit {lone}")))
    );
    Ok(())
}

// who reads does not change what is read, and reading writes nothing: not the database, not the file of the session.
#[test]
fn the_same_ladder_for_every_reader_and_nothing_is_written() -> TestResult {
    let (sandbox, _) = ready()?;
    let site = site(&sandbox)?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &site.gamma])?;
    let file = folder(&sandbox).join("s1.json");
    let before = (
        snapshot(&sandbox)?,
        std::fs::read(&file)?,
        std::fs::metadata(&file)?.modified()?,
        names(&folder(&sandbox)),
    );
    let first = ask(&sandbox, "ana", Some("s1"), None)?;
    for reader in ["bo", "wil", "kai"] {
        let other = ask(&sandbox, reader, Some("s1"), None)?;
        assert_eq!(other.code, 0, "{other:?}");
        assert_eq!(other.stdout, first.stdout, "{reader}");
    }
    let after = (
        snapshot(&sandbox)?,
        std::fs::read(&file)?,
        std::fs::metadata(&file)?.modified()?,
        names(&folder(&sandbox)),
    );
    assert_eq!(before, after);
    assert_eq!(rung(&sandbox, "s1")?, site.gamma);
    Ok(())
}
