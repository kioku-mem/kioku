//! `kioku list --today`: the tasks touched today, with their state and the closed ones last, without ideas or the
//! parent of the ideas, alone or with the place; "today" is the day of the clock in UTC, whatever the time zone of
//! the process.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use ideas::{first_line, idea, listed, sorted};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tasks::{open, ready, said, take, text};

/// Waits until the UTC clock is at least three minutes away from the change of day, so that a case never sees the
/// day change under it.
fn away_from_midnight() {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let left = 86_400_u64.saturating_sub(seconds % 86_400);
    if left <= 180 {
        std::thread::sleep(std::time::Duration::from_secs(left.saturating_add(3)));
    }
}

fn utc_day(sandbox: &Sandbox, modifier: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT strftime('%Y-%m-%d', 'now', ?1)",
        [modifier],
        |row| row.get(0),
    )?)
}

/// Dates everything the house holds five days ago: from here on a task is touched today only by what is done now.
fn age(sandbox: &Sandbox) -> TestResult {
    let old = format!("{}T12:00:00.000Z", utc_day(sandbox, "-5 days")?);
    sandbox.raw()?.execute_batch(&format!(
        "DROP TRIGGER event_keep; DROP TRIGGER task_keep; DROP TRIGGER task_note_keep; DROP TRIGGER task_step_keep;
         DROP TRIGGER memory_keep; DROP TRIGGER jot_keep;
         UPDATE event SET at = '{old}'; UPDATE task SET created_at = '{old}'; UPDATE task_note SET created_at = '{old}';
         UPDATE task_step SET at = '{old}'; UPDATE memory SET created_at = '{old}'; UPDATE jot SET created_at = '{old}';"
    ))?;
    Ok(())
}

/// Dates every fact of one task at `stamp`.
fn date_task(sandbox: &Sandbox, id: &str, stamp: &str) -> TestResult {
    sandbox.raw()?.execute_batch(&format!(
        "UPDATE event SET at = '{stamp}' WHERE task = '{id}'; UPDATE task SET created_at = '{stamp}' WHERE id = '{id}';
         UPDATE task_note SET created_at = '{stamp}' WHERE task = '{id}'; UPDATE task_step SET at = '{stamp}' WHERE task = '{id}';"
    ))?;
    Ok(())
}

/// Runs the program with the time zone of the process set to `zone`.
fn run_in_zone(
    sandbox: &Sandbox,
    agent: &str,
    zone: &str,
    args: &[&str],
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kioku"));
    let done = harness::emptied(&mut command)
        .args(args)
        .env(kioku_core::platform::USER_HOME_VAR, sandbox.user_home())
        .env("TZ", zone)
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", agent)
        .current_dir(sandbox.house())
        .stdin(Stdio::null())
        .output()?;
    Ok(Out {
        code: done.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&done.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&done.stderr).into_owned(),
    })
}

/// A house in which, five days ago, lived a quiet task of each kind, and today some of them are touched.
struct Week {
    sandbox: Sandbox,
    app: PathBuf,
    day: String,
    quiet: String,
    noted: String,
    remembered: String,
    closing: String,
    jotted: String,
    taken: String,
    midnight: String,
    almost: String,
    fresh: String,
    fresh_app: String,
}

fn week() -> Result<Week, Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    away_from_midnight();
    let day = utc_day(&sandbox, "+0 days")?;
    let quiet = open(&sandbox, "ana", "Quiet lantern")?;
    let noted = open(&sandbox, "ana", "Noted kettle")?;
    let remembered = open(&sandbox, "ana", "Remembered anchor")?;
    let closing = open(&sandbox, "ana", "Closing basket")?;
    let jotted = open(&sandbox, "ana", "Jotted compass")?;
    let taken = open(&sandbox, "ana", "Taken ladder")?;
    let midnight = open(&sandbox, "ana", "Midnight sharp")?;
    let almost = open(&sandbox, "ana", "Almost midnight")?;
    idea(&sandbox, "ana", "An old thought")?;
    age(&sandbox)?;
    let today = utc_day(&sandbox, "+0 days")?;
    let yesterday = utc_day(&sandbox, "-1 day")?;
    date_task(&sandbox, &midnight, &format!("{today}T00:00:00.000Z"))?;
    date_task(&sandbox, &almost, &format!("{yesterday}T23:59:59.999Z"))?;
    said(&sandbox, "ana", 0, &["note", &noted, "A fresh note"])?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &remembered,
            "--kind",
            "lesson",
            "A fresh lesson",
            "A memory made today",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &closing, "--abandoned", "--reason", "Closed today"],
    )?;
    said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &jotted, "A jot left today"],
    )?;
    take(&sandbox, "ana", &taken)?;
    let fresh = open(&sandbox, "bo", "Fresh hammer")?;
    let made = sandbox
        .kioku(&["open", "--why", "x", "Gleaming shovel"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let fresh_app = tasks::opened_id(&made);
    said(&sandbox, "ana", 0, &["show", &quiet])?;
    said(&sandbox, "ana", 0, &["history", &quiet])?;
    Ok(Week {
        sandbox,
        app,
        day,
        quiet,
        noted,
        remembered,
        closing,
        jotted,
        taken,
        midnight,
        almost,
        fresh,
        fresh_app,
    })
}

fn names(ids: &[&String]) -> Vec<String> {
    let mut found: Vec<String> = ids.iter().map(|id| (*id).clone()).collect();
    found.sort();
    found
}

// what is touched today comes: a task opened, noted, with a memory saved in it, closed, taken or opened today; what
// is not touched, or only read, or only jotted by a worker, does not; each line says its state and the closed one
// is the last.
#[test]
fn today_has_what_was_touched_today_and_leaves_the_quiet_alone() -> TestResult {
    let w = week()?;
    let s = &w.sandbox;
    let out = said(s, "ana", 0, &["list", "--today"])?;
    assert_eq!(
        first_line(&out),
        "drawer home: tasks touched today",
        "{out:?}"
    );
    let want = names(&[
        &w.noted,
        &w.remembered,
        &w.closing,
        &w.taken,
        &w.midnight,
        &w.fresh,
    ]);
    assert_eq!(sorted(&out), want, "{out:?}");
    for (id, state) in [
        (&w.taken, "active"),
        (&w.noted, "open"),
        (&w.fresh, "open"),
        (&w.closing, "closed"),
    ] {
        assert!(
            out.stdout
                .lines()
                .any(|line| line.starts_with(&format!("{id} | {state} | "))),
            "{id} {state}: {out:?}"
        );
    }
    assert!(out.stdout.contains("abandoned"), "{out:?}");
    assert_eq!(listed(&out).last(), Some(&w.closing), "{out:?}");
    assert!(!first_line(&out).contains("--"), "{out:?}");
    // the quiet ones, the one of yesterday, the one only jotted and the one of another drawer stay out
    for id in [&w.quiet, &w.jotted, &w.almost, &w.fresh_app] {
        assert!(!out.stdout.contains(id.as_str()), "{id}: {out:?}");
    }
    // the active ones come before the open ones, as in any list
    let order = listed(&out);
    let at = |id: &String| order.iter().position(|found| found == id);
    assert!(at(&w.taken) < at(&w.noted), "{order:?}");
    Ok(())
}

// the place: another drawer with --drawer, every drawer with --all (each line says its drawer, the closed one is
// still last), and --limit with the count of the rest.
#[test]
fn today_takes_the_place_and_the_limit_of_any_list() -> TestResult {
    let w = week()?;
    let s = &w.sandbox;
    let app = said(s, "ana", 0, &["list", "--today", "--drawer", "app"])?;
    assert_eq!(
        first_line(&app),
        "drawer app: tasks touched today",
        "{app:?}"
    );
    assert_eq!(listed(&app), std::slice::from_ref(&w.fresh_app), "{app:?}");
    let all = said(s, "ana", 0, &["list", "--today", "--all"])?;
    assert_eq!(
        first_line(&all),
        "every drawer: tasks touched today",
        "{all:?}"
    );
    let want = names(&[
        &w.noted,
        &w.remembered,
        &w.closing,
        &w.taken,
        &w.midnight,
        &w.fresh,
        &w.fresh_app,
    ]);
    assert_eq!(sorted(&all), want, "{all:?}");
    assert!(
        all.stdout
            .lines()
            .any(|line| line.starts_with(&w.fresh_app) && line.contains("drawer app")),
        "{all:?}"
    );
    assert_eq!(listed(&all).last(), Some(&w.closing), "{all:?}");
    let few = said(s, "ana", 0, &["list", "--today", "--limit", "2"])?;
    assert_eq!(listed(&few).len(), 2, "{few:?}");
    assert!(
        few.stdout.contains("4 more") && few.stdout.contains("--limit"),
        "{few:?}"
    );
    s.add_drawer("old", "projects/old")?;
    let empty = said(s, "ana", 0, &["list", "--today", "--drawer", "old"])?;
    assert!(
        listed(&empty).is_empty() && empty.stdout.contains("none touched today"),
        "{empty:?}"
    );
    Ok(())
}

// the ideas and the parent of the ideas are not work: they do not come, new or old, and the parent that an idea
// made today does not come either.
#[test]
fn today_leaves_out_the_ideas_and_the_parent_of_the_ideas() -> TestResult {
    let w = week()?;
    let s = &w.sandbox;
    let before = said(s, "ana", 0, &["list", "--today"])?;
    let new_idea = idea(s, "ana", "A new thought")?;
    let made = s
        .kioku(&["open", "--idea", "A new app thought"])
        .agent("ana")
        .dir(&w.app)
        .run()?;
    let app_idea = tasks::opened_id(&made);
    for args in [
        vec!["list", "--today"],
        vec!["list", "--today", "--all"],
        vec!["list", "--today", "--drawer", "app"],
    ] {
        let out = said(s, "ana", 0, &args)?;
        assert!(!out.stdout.contains("Ideas of"), "{args:?}: {out:?}");
        for id in [&new_idea, &app_idea] {
            assert!(!out.stdout.contains(id.as_str()), "{args:?}: {out:?}");
        }
    }
    let after = said(s, "ana", 0, &["list", "--today"])?;
    assert_eq!(after.stdout, before.stdout);
    // the ideas have their own list, and they are touched today there
    let ideas = said(s, "ana", 0, &["list", "--ideas"])?;
    assert!(ideas.stdout.contains(&new_idea), "{ideas:?}");
    Ok(())
}

// today is the day of the UTC clock: the first instant of today counts and the last of yesterday does not, and
// the same list comes whatever the time zone of the process, to the east or to the west of UTC.
#[test]
fn today_is_the_utc_day_whatever_the_time_zone() -> TestResult {
    let w = week()?;
    let s = &w.sandbox;
    let want = names(&[
        &w.noted,
        &w.remembered,
        &w.closing,
        &w.taken,
        &w.midnight,
        &w.fresh,
    ]);
    for zone in ["UTC-14", "UTC+12", "UTC"] {
        let out = run_in_zone(s, "ana", zone, &["list", "--today"])?;
        assert_eq!(out.code, 0, "{zone}: {out:?}");
        assert_eq!(sorted(&out), want, "{zone}: {out:?}");
        assert!(!out.stdout.contains(w.almost.as_str()), "{zone}: {out:?}");
    }
    let day = utc_day(s, "+0 days")?;
    let first = text(
        s,
        &format!(
            "SELECT substr(at, 1, 10) FROM event WHERE task = '{}' LIMIT 1",
            w.midnight
        ),
    )?;
    assert_eq!(first, day);
    Ok(())
}

// --today goes alone, or with the place; with any other filter it is a usage error that names it and writes
// nothing; the worker reads, and an agent tied to other drawers is refused as in any list.
#[test]
fn today_goes_alone_and_is_read_by_who_reads() -> TestResult {
    let w = week()?;
    let s = &w.sandbox;
    for other in [
        vec!["--open"],
        vec!["--active"],
        vec!["--parked"],
        vec!["--closed"],
        vec!["--ideas"],
        vec!["--by", "bo"],
        vec!["--open", "--drawer", "app"],
    ] {
        let mut args = vec!["list", "--today"];
        args.extend(other.iter().copied());
        let out = said(s, "ana", 2, &args)?;
        assert!(out.stderr.contains("--today"), "{args:?}: {out:?}");
    }
    said(
        s,
        "ana",
        2,
        &["list", "--today", "--all", "--drawer", "app"],
    )?;
    let by_worker = said(s, "wil", 0, &["list", "--today"])?;
    assert!(by_worker.stdout.contains(&w.noted), "{by_worker:?}");
    let tied = s
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    let refused = said(s, "tia", 1, &["list", "--today"])?;
    assert!(refused.stderr.contains("tied"), "{refused:?}");
    // the day did not change under the case
    assert_eq!(utc_day(s, "+0 days")?, w.day);
    Ok(())
}
