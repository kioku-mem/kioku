//! Closing a task as done stops once, without writing anything and with code 4, when what the task keeps names an
//! older live step of its own work by its id (steps that talk about the same are in `task_alike`);
//! `--also`, `--keep` and `--keep-all` answer.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use tasks::{opened_id, ready, refused, said, said_past_the_door, state, take, text};

type Failing<T> = Result<T, Box<dyn std::error::Error>>;

/// A work with an older step, another one, the task that closes and the memory it keeps, which names the older step.
struct Work {
    mother: String,
    old: String,
    other: String,
    closer: String,
    memory: i64,
}

fn open(sandbox: &Sandbox, parent: Option<&str>, title: &str) -> Failing<String> {
    // each task says a word of its own, so that none of them talks about the same as another
    let why = format!("w{title}");
    let mut args = vec!["open", "--why", &why];
    if let Some(parent) = parent {
        args.extend(["--parent", parent]);
    }
    args.extend(["--", title]);
    Ok(opened_id(&said(sandbox, "ana", 0, &args)?))
}

fn keep_memory(sandbox: &Sandbox, task: &str, title: &str, body: &str) -> Failing<i64> {
    let out = said_past_the_door(
        sandbox,
        "ana",
        &[
            "save", "--task", task, "--kind", "lesson", "--", title, body,
        ],
    )?;
    out.stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| format!("no number in {out:?}").into())
}

/// A work whose closing task keeps a memory that names the older step.
fn build(sandbox: &Sandbox, n: usize) -> Failing<Work> {
    build_with(sandbox, n, true)
}

/// A work whose closing task keeps a memory that names nothing.
fn build_mute(sandbox: &Sandbox, n: usize) -> Failing<Work> {
    build_with(sandbox, n, false)
}

fn build_with(sandbox: &Sandbox, n: usize, names_old: bool) -> Failing<Work> {
    let work = open(sandbox, None, &format!("Work{n}"))?;
    let old = open(sandbox, Some(&work), &format!("Old{n}"))?;
    let other = open(sandbox, Some(&work), &format!("Other{n}"))?;
    let closer = open(sandbox, Some(&work), &format!("Closer{n}"))?;
    let body = if names_old {
        format!("This answers {old} and nothing else")
    } else {
        "Nothing is named here".to_owned()
    };
    let memory = keep_memory(sandbox, &closer, &format!("Keys{n}"), &body)?;
    Ok(Work {
        mother: work,
        old,
        other,
        closer,
        memory,
    })
}

/// The arguments that close the closing task of `work` as done, and then `extra`.
fn closing(work: &Work, extra: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["close", &work.closer, "--done", "--proof"]
        .iter()
        .map(ToString::to_string)
        .collect();
    args.push(work.memory.to_string());
    args.extend(["--reason".to_owned(), "Keys tuned".to_owned()]);
    args.extend(extra.iter().map(ToString::to_string));
    args
}

fn close_code(sandbox: &Sandbox, code: i32, work: &Work, extra: &[&str]) -> Failing<Out> {
    let args = closing(work, extra);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    if code == 0 {
        said(sandbox, "ana", 0, &refs)
    } else {
        refused(sandbox, "ana", code, &refs)
    }
}

/// The ids of the steps that the stop asks about.
fn asked(out: &Out) -> Vec<String> {
    let mut found: Vec<String> = out
        .stdout
        .lines()
        .filter_map(|line| line.strip_prefix("ask "))
        .filter_map(|rest| rest.split(' ').next())
        .map(str::to_owned)
        .collect();
    found.sort();
    found
}

fn has_line_with(out: &Out, start: &str) -> bool {
    out.stdout.lines().any(|line| line.starts_with(start))
}

// the stop: code 4 on the standard output, nothing written; it asks about the older step that the memory names and only
// shows the others; it tells how to answer.
#[test]
fn the_closing_stops_once_for_an_older_step_that_it_names() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = build(&sandbox, 1)?;
    let later = open(&sandbox, Some(&work.mother), "Later1")?;
    keep_memory(
        &sandbox,
        &work.closer,
        "More1",
        &format!("Also {later} and the root {}", work.mother),
    )?;
    let out = close_code(&sandbox, 4, &work, &[])?;
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(
        out.stdout
            .starts_with(&format!("not closed {} |", work.closer)),
        "{out:?}"
    );
    assert_eq!(asked(&out), vec![work.old.clone()], "{out:?}");
    assert!(
        has_line_with(&out, &format!("see {} |", work.other)),
        "{out:?}"
    );
    assert!(has_line_with(&out, &format!("see {later} |")), "{out:?}");
    assert!(!out.stdout.contains("more in the work"), "{out:?}");
    assert!(
        out.stdout.contains("--also") && out.stdout.contains("--keep"),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &work.closer)?, "open -");
    assert_eq!(state(&sandbox, &work.old)?, "open -");
    Ok(())
}

// the answers: `--keep` closes the task and leaves the step; `--also` closes both with the same proof and a reason that
// names the task, and says so; `--keep-all` leaves every step.
#[test]
fn the_answers_let_the_task_close() -> TestResult {
    let (sandbox, _) = ready()?;
    let kept = build(&sandbox, 1)?;
    let out = close_code(&sandbox, 0, &kept, &["--keep", &kept.old])?;
    assert_eq!(out.stdout, format!("closed {} (done)\n", kept.closer));
    assert_eq!(state(&sandbox, &kept.old)?, "open -");
    let both = build(&sandbox, 2)?;
    close_code(&sandbox, 4, &both, &[])?;
    let out = close_code(&sandbox, 0, &both, &["--also", &both.old])?;
    assert_eq!(
        out.stdout,
        format!("closed {} (done)\nalso closed: {}\n", both.closer, both.old)
    );
    let step = format!(
        "SELECT state || '|' || proof FROM task WHERE id = '{}'",
        both.old
    );
    assert_eq!(
        text(&sandbox, &step)?,
        format!("closed|memory #{}", both.memory)
    );
    let why = format!("SELECT close_reason FROM task WHERE id = '{}'", both.old);
    assert!(text(&sandbox, &why)?.contains(&both.closer));
    let history = said(&sandbox, "bo", 0, &["history", &both.old])?;
    let line = history
        .stdout
        .lines()
        .find(|line| line.contains("| ana | closed"));
    let line = line.ok_or("no closed line in the history")?;
    assert!(
        line.contains(&both.closer) && line.contains(&format!("memory #{}", both.memory)),
        "{line}"
    );
    assert_eq!(state(&sandbox, &both.other)?, "open -");
    let all = build(&sandbox, 3)?;
    close_code(&sandbox, 0, &all, &["--keep-all"])?;
    assert_eq!(state(&sandbox, &all.old)?, "open -");
    Ok(())
}

// what is left unanswered stops again; the stop names at most three lines and counts the others of the work.
#[test]
fn what_is_left_unanswered_stops_again_and_three_lines_are_the_most() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = build(&sandbox, 1)?;
    let second = open(&sandbox, Some(&work.mother), "Old1b")?;
    let closer = open(&sandbox, Some(&work.mother), "Closer1b")?;
    let body = format!("This answers {} and {second}", work.old);
    let memory = keep_memory(&sandbox, &closer, "Two", &body)?;
    let two = Work {
        closer,
        memory,
        ..work
    };
    let out = close_code(&sandbox, 4, &two, &[])?;
    assert_eq!(asked(&out).len(), 2, "{out:?}");
    let out = close_code(&sandbox, 4, &two, &["--keep", &two.old])?;
    assert_eq!(asked(&out), vec![second.clone()], "{out:?}");
    close_code(&sandbox, 0, &two, &["--keep", &two.old, "--also", &second])?;
    let root = open(&sandbox, None, "WorkCap")?;
    let mut names = Vec::new();
    for number in 0..4 {
        names.push(open(&sandbox, Some(&root), &format!("Cap{number}"))?);
    }
    let closer = open(&sandbox, Some(&root), "CloserCap")?;
    let memory = keep_memory(
        &sandbox,
        &closer,
        "Cap",
        &format!("Names {}", names.join(" ")),
    )?;
    let capped = Work {
        mother: root,
        old: names.remove(0),
        other: names.remove(0),
        closer,
        memory,
    };
    let out = close_code(&sandbox, 4, &capped, &[])?;
    assert_eq!(
        out.stdout
            .lines()
            .filter(|line| line.starts_with("ask "))
            .count(),
        3,
        "{out:?}"
    );
    assert!(
        out.stdout.lines().any(|line| line == "1 more in the work"),
        "{out:?}"
    );
    let first = asked(&out);
    let mut extra = Vec::new();
    for id in &first {
        extra.extend(["--keep", id.as_str()]);
    }
    let again = close_code(&sandbox, 4, &capped, &extra)?;
    assert_eq!(asked(&again).len(), 1, "{again:?}");
    assert!(!first.contains(&asked(&again)[0]), "{again:?}");
    close_code(&sandbox, 0, &capped, &["--keep-all"])?;
    Ok(())
}

// how a step is named: by its id as a whole word in the reason, in a memory of the closing task or in a memory of the
// step that names the closing task, at any depth of the work but not the mother; glued to other letters or digits it
// is no name, and a step born after the closing task is shown, not asked.
#[test]
fn a_step_is_named_by_its_id_as_a_whole_word() -> TestResult {
    let (sandbox, _) = ready()?;
    let by_reason = build_mute(&sandbox, 1)?;
    let args = [
        "close",
        &by_reason.closer,
        "--done",
        "--proof",
        &by_reason.memory.to_string(),
        "--reason",
    ];
    let reason = format!("This also covers {}.", by_reason.old);
    let mut with = args.to_vec();
    with.push(&reason);
    let out = refused(&sandbox, "ana", 4, &with)?;
    assert_eq!(asked(&out), vec![by_reason.old.clone()], "{out:?}");
    let back = build_mute(&sandbox, 2)?;
    keep_memory(
        &sandbox,
        &back.old,
        "Related",
        &format!("Looks like {}", back.closer),
    )?;
    let out = close_code(&sandbox, 4, &back, &[])?;
    assert_eq!(asked(&out), vec![back.old.clone()], "{out:?}");
    let glued = build_mute(&sandbox, 3)?;
    let body = format!("See x{0} and {0}z and a-{0} here", glued.old);
    let memory = keep_memory(&sandbox, &glued.closer, "Glued", &body)?;
    let proof = Work { memory, ..glued };
    let out = close_code(&sandbox, 0, &proof, &[])?;
    assert_eq!(out.stdout, format!("closed {} (done)\n", proof.closer));
    Ok(())
}

// a grandchild of the work counts, the mother does not, and an older step is the only one that stops: one that was
// born after the closing task is only shown, and a memory that was replaced names nothing.
#[test]
fn the_work_is_the_whole_tree_and_only_older_steps_stop() -> TestResult {
    let (sandbox, _) = ready()?;
    let root = open(&sandbox, None, "WorkDeep")?;
    let other = open(&sandbox, Some(&root), "OtherDeep")?;
    let grandchild = open(&sandbox, Some(&other), "Deep1")?;
    let closer = open(&sandbox, Some(&root), "CloserDeep")?;
    let body = format!("Names {grandchild} and the root {root}");
    let memory = keep_memory(&sandbox, &closer, "Deep", &body)?;
    let deep = Work {
        mother: root,
        old: grandchild.clone(),
        other,
        closer,
        memory,
    };
    let out = close_code(&sandbox, 4, &deep, &[])?;
    assert_eq!(asked(&out), vec![grandchild.clone()], "{out:?}");
    close_code(&sandbox, 0, &deep, &["--also", &grandchild])?;
    assert_eq!(state(&sandbox, &grandchild)?, "closed ana");
    let newer = build_mute(&sandbox, 2)?;
    let later = open(&sandbox, Some(&newer.mother), "Later2")?;
    let memory = keep_memory(&sandbox, &newer.closer, "Later", &format!("Names {later}"))?;
    let newer = Work { memory, ..newer };
    let out = close_code(&sandbox, 0, &newer, &[])?;
    assert_eq!(out.stdout, format!("closed {} (done)\n", newer.closer));
    let old = build(&sandbox, 3)?;
    let replaced = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &old.memory.to_string(),
            "--reason",
            "Better",
            "--",
            "Keys3 again",
            "Nothing is named here",
        ],
    )?;
    let number: i64 = replaced
        .stdout
        .strip_prefix("saved #")
        .and_then(|r| r.split(' ').next())
        .and_then(|d| d.parse().ok())
        .ok_or("no number")?;
    let current = Work {
        memory: number,
        ..old
    };
    let out = close_code(&sandbox, 0, &current, &[])?;
    assert_eq!(out.stdout, format!("closed {} (done)\n", current.closer));
    Ok(())
}

// an answer about a task that is not a live task of the work is badly written, names the task and is looked at before
// the stop; answers while abandoning are badly written too, and abandoning never stops.
#[test]
fn a_wrong_answer_is_badly_written_before_the_stop() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = build(&sandbox, 1)?;
    let outside = open(&sandbox, None, "Outside1")?;
    let out = close_code(&sandbox, 2, &work, &["--also", &outside])?;
    assert!(out.stderr.contains(&outside), "{out:?}");
    let out = close_code(&sandbox, 2, &work, &["--keep", &outside])?;
    assert!(out.stderr.contains(&outside), "{out:?}");
    let out = close_code(&sandbox, 2, &work, &["--also", "home-zzzz"])?;
    assert!(out.stderr.contains("home-zzzz"), "{out:?}");
    let own = close_code(&sandbox, 2, &work, &["--also", &work.mother])?;
    assert!(own.stderr.contains(&work.mother), "{own:?}");
    let both = close_code(
        &sandbox,
        2,
        &work,
        &["--also", &work.old, "--keep", &work.old],
    )?;
    assert!(both.stderr.contains(&work.old), "{both:?}");
    let abandon = ["close", &work.closer, "--abandoned", "--reason", "Dropped"];
    for option in [["--also", work.old.as_str()], ["--keep", work.old.as_str()]] {
        let mut args = abandon.to_vec();
        args.extend(option);
        let out = refused(&sandbox, "ana", 2, &args)?;
        assert!(out.stderr.contains("--also"), "{out:?}");
    }
    let mut args = abandon.to_vec();
    args.push("--keep-all");
    refused(&sandbox, "ana", 2, &args)?;
    let closed = said(&sandbox, "ana", 0, &abandon)?;
    assert_eq!(
        closed.stdout,
        format!("closed {} (abandoned)\n", work.closer)
    );
    assert_eq!(state(&sandbox, &work.old)?, "open -");
    Ok(())
}

// a step that another agent holds is shown by the stop but not closed together with the task: nothing is written; the
// task still closes when the step is kept.
#[test]
fn a_step_held_by_another_agent_is_not_closed_together() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = build(&sandbox, 1)?;
    take(&sandbox, "bo", &work.old)?;
    let out = close_code(&sandbox, 4, &work, &[])?;
    assert!(out.stdout.contains("held by bo"), "{out:?}");
    let held = close_code(&sandbox, 1, &work, &["--also", &work.old])?;
    assert!(held.stderr.contains("held by bo"), "{held:?}");
    assert_eq!(state(&sandbox, &work.closer)?, "open -");
    close_code(&sandbox, 0, &work, &["--keep", &work.old])?;
    assert_eq!(state(&sandbox, &work.old)?, "active bo");
    Ok(())
}

// the step that closes together is held to the rule of the commit like any other: a step that says when it is done needs
// a commit that exists, and when it has none the whole closing is refused.
#[test]
fn a_step_closed_together_needs_its_commit() -> TestResult {
    let (sandbox, app) = ready()?;
    sandbox.git(&app, &["init", "-q"])?;
    sandbox.git(&app, &["commit", "-q", "--allow-empty", "-m", "one"])?;
    let open_in_app = |parent: Option<&str>, title: &str, rod: bool| -> Failing<String> {
        let mut args = vec!["open", "--drawer", "app", "--why", "x"];
        if let Some(parent) = parent {
            args.extend(["--parent", parent]);
        }
        if rod {
            args.extend(["--done-when", "It is done"]);
        }
        args.extend(["--", title]);
        Ok(opened_id(&said(&sandbox, "ana", 0, &args)?))
    };
    let work = open_in_app(None, "Work", false)?;
    let step = open_in_app(Some(&work), "Step", true)?;
    let closer = open_in_app(Some(&work), "Closer", false)?;
    keep_memory(&sandbox, &closer, "Keys", &format!("This answers {step}"))?;
    let args = [
        "close",
        &closer,
        "--done",
        "--proof",
        "abcdef1234",
        "--reason",
        "Keys tuned",
        "--also",
        &step,
    ];
    let out = refused(&sandbox, "ana", 1, &args)?;
    assert!(
        out.stderr.contains("abcdef1234") && out.stderr.contains("exist"),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &closer)?, "open -");
    assert_eq!(state(&sandbox, &step)?, "open -");
    Ok(())
}
