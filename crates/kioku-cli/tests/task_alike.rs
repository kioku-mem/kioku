//! Closing a task as done stops once, without writing anything and with code 4, when a live step of its own work that is
//! older than it talks about the same; `--also`, `--keep` and `--keep-all` answer, and the stop shows what it asks.

#[path = "support/alike.rs"]
mod alike;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use alike::{
    Closer, Failing, REASON, WHY, asked, asked_in_order, close, close_with, closed_line, closer,
    keep, line_with, open, shown,
};
use harness::{Sandbox, TestResult};
use tasks::{ready, said, state, take, text};

/// What an older step of these tests says when it talks about the same as the closing task: seven of its nine words.
const OLDER_WHY: &str = "regild the pendulum bob with brass gold leaf";
/// What a step says when it talks about something else.
const OTHER_WHY: &str = "planks for the scaffold platform";

/// A work with an older step that talks about the same, and the task that closes.
struct Work {
    older: String,
    closer: Closer,
}

fn work(sandbox: &Sandbox, n: usize) -> Failing<Work> {
    let mother = open(
        sandbox,
        None,
        &format!("Hall{n} of stones"),
        &format!("Tower{n}"),
    )?;
    let older = open(sandbox, Some(&mother), OLDER_WHY, &format!("Regild{n}"))?;
    let closer = closer(sandbox, &mother, n, WHY)?;
    Ok(Work { older, closer })
}

// the stop: code 4 on the standard output, nothing written; it asks about the older step that talks about the same and
// only shows the others of the work; the mother, a step born later and a step of another work do not stop it.
#[test]
fn an_older_step_that_talks_about_the_same_stops_the_closing_once() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, WHY, "Tower1")?;
    let older = open(&sandbox, Some(&mother), OLDER_WHY, "Regild1")?;
    let other = open(&sandbox, Some(&mother), OTHER_WHY, "Lumber1")?;
    let closing = closer(&sandbox, &mother, 1, WHY)?;
    let newer = open(&sandbox, Some(&mother), WHY, "Polish1")?;
    let outside = open(&sandbox, None, WHY, "Gild1")?;
    let out = close(&sandbox, 4, &closing, &[])?;
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(
        out.stdout
            .starts_with(&format!("not closed {} |", closing.id)),
        "{out:?}"
    );
    let first = out.stdout.lines().next().unwrap_or_default();
    assert!(
        first.contains("alike") && !first.contains("names"),
        "{out:?}"
    );
    assert!(first.ends_with("nothing was written"), "{out:?}");
    assert_eq!(asked(&out), vec![older.clone()], "{out:?}");
    assert_eq!(
        line_with(&out, &format!("ask {older} |")),
        Some(format!("ask {older} | open | Regild1 | alike (7 of 9 words)").as_str()),
        "{out:?}"
    );
    assert!(
        line_with(&out, &format!("see {other} |")).is_some(),
        "{out:?}"
    );
    assert!(
        line_with(&out, &format!("see {newer} |")).is_some(),
        "{out:?}"
    );
    assert!(!out.stdout.contains(&outside), "{out:?}");
    assert!(!out.stdout.contains(&mother), "{out:?}");
    assert!(!out.stdout.contains("more in the work"), "{out:?}");
    assert!(
        out.stdout.contains("--also") && out.stdout.contains("--keep"),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &closing.id)?, "open -");
    assert_eq!(state(&sandbox, &older)?, "open -");
    Ok(())
}

// the answers: `--keep` closes the task and leaves the step; `--also` closes both with the same proof and a reason that
// names the task; `--keep-all` leaves every step.
#[test]
fn the_answers_let_the_task_close() -> TestResult {
    let (sandbox, _) = ready()?;
    let kept = work(&sandbox, 1)?;
    let out = close(&sandbox, 0, &kept.closer, &["--keep", &kept.older])?;
    assert_eq!(out.stdout, closed_line(&kept.closer));
    assert_eq!(state(&sandbox, &kept.older)?, "open -");
    let both = work(&sandbox, 2)?;
    close(&sandbox, 4, &both.closer, &[])?;
    let out = close(&sandbox, 0, &both.closer, &["--also", &both.older])?;
    assert_eq!(
        out.stdout,
        format!("{}also closed: {}\n", closed_line(&both.closer), both.older)
    );
    let step = format!(
        "SELECT state || '|' || proof FROM task WHERE id = '{}'",
        both.older
    );
    assert_eq!(
        text(&sandbox, &step)?,
        format!("closed|memory #{}", both.closer.proof)
    );
    let why = format!("SELECT close_reason FROM task WHERE id = '{}'", both.older);
    assert!(text(&sandbox, &why)?.contains(&both.closer.id));
    let history = said(&sandbox, "bo", 0, &["history", &both.older])?;
    let line = history
        .stdout
        .lines()
        .find(|line| line.contains("| ana | closed"))
        .ok_or("no closed line in the history")?;
    assert!(line.contains(&both.closer.id), "{line}");
    let all = work(&sandbox, 3)?;
    close(&sandbox, 0, &all.closer, &["--keep-all"])?;
    assert_eq!(state(&sandbox, &all.older)?, "open -");
    Ok(())
}

// a step that is left unanswered stops the closing again, and what does not come out cannot be answered for.
#[test]
fn what_is_left_unanswered_stops_again() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall1 of stones", "Tower1")?;
    let first = open(&sandbox, Some(&mother), OLDER_WHY, "Regild1")?;
    let second = open(&sandbox, Some(&mother), OLDER_WHY, "Gilded1")?;
    let closing = closer(&sandbox, &mother, 1, WHY)?;
    let mut both = vec![first.clone(), second.clone()];
    both.sort();
    let out = close(&sandbox, 4, &closing, &[])?;
    assert_eq!(asked(&out), both, "{out:?}");
    let out = close(&sandbox, 4, &closing, &["--keep", &first])?;
    assert_eq!(asked(&out), vec![second.clone()], "{out:?}");
    let outside = open(&sandbox, None, OLDER_WHY, "Gild1")?;
    let out = close(&sandbox, 2, &closing, &["--also", &outside])?;
    assert!(out.stderr.contains(&outside), "{out:?}");
    close(
        &sandbox,
        0,
        &closing,
        &["--keep", &first, "--also", &second],
    )?;
    assert_eq!(state(&sandbox, &second)?, "closed ana");
    assert_eq!(state(&sandbox, &first)?, "open -");
    Ok(())
}

// with no older step that talks about the same, the closing is as it always was: one line, and what only looks like it
// (a step born later, the mother, another work) stays as it was.
#[test]
fn with_nothing_alike_the_task_closes_in_one_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, WHY, "Tower1")?;
    let other = open(&sandbox, Some(&mother), OTHER_WHY, "Lumber1")?;
    let closing = closer(&sandbox, &mother, 1, WHY)?;
    let newer = open(&sandbox, Some(&mother), WHY, "Polish1")?;
    open(&sandbox, None, WHY, "Gild1")?;
    let out = close(&sandbox, 0, &closing, &[])?;
    assert_eq!(out.stdout, closed_line(&closing));
    assert_eq!(state(&sandbox, &other)?, "open -");
    assert_eq!(state(&sandbox, &newer)?, "open -");
    assert_eq!(state(&sandbox, &mother)?, "open -");
    Ok(())
}

// abandoning never stops.
#[test]
fn abandoning_never_stops() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = work(&sandbox, 1)?;
    let abandon = [
        "close",
        &work.closer.id,
        "--abandoned",
        "--reason",
        "Dropped",
    ];
    let out = said(&sandbox, "ana", 0, &abandon)?;
    assert_eq!(
        out.stdout,
        format!("closed {} (abandoned)\n", work.closer.id)
    );
    assert_eq!(state(&sandbox, &work.older)?, "open -");
    Ok(())
}

// a grandchild of the work counts, the mother does not, even when it talks about the same.
#[test]
fn a_grandchild_of_the_work_counts_and_the_mother_does_not() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, WHY, "Tower1")?;
    let child = open(&sandbox, Some(&mother), OTHER_WHY, "Lumber1")?;
    let grandchild = open(&sandbox, Some(&child), OLDER_WHY, "Regild1")?;
    let closing = closer(&sandbox, &mother, 1, WHY)?;
    let out = close(&sandbox, 4, &closing, &[])?;
    assert_eq!(asked(&out), vec![grandchild.clone()], "{out:?}");
    assert!(!out.stdout.contains(&format!("{mother} |")), "{out:?}");
    close(&sandbox, 0, &closing, &["--also", &grandchild])?;
    assert_eq!(state(&sandbox, &grandchild)?, "closed ana");
    assert_eq!(state(&sandbox, &mother)?, "open -");
    Ok(())
}

// a step that another agent holds is asked about and says who holds it; it is not closed together with the task.
#[test]
fn an_alike_step_held_by_another_agent_is_not_closed_together() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = work(&sandbox, 1)?;
    take(&sandbox, "bo", &work.older)?;
    let out = close(&sandbox, 4, &work.closer, &[])?;
    let line = line_with(&out, &format!("ask {} |", work.older)).ok_or("no ask line")?;
    assert!(
        line.contains("held by bo") && line.contains("alike"),
        "{line}"
    );
    let held = close(&sandbox, 1, &work.closer, &["--also", &work.older])?;
    assert!(held.stderr.contains("held by bo"), "{held:?}");
    assert_eq!(state(&sandbox, &work.closer.id)?, "open -");
    close(&sandbox, 0, &work.closer, &["--keep", &work.older])?;
    assert_eq!(state(&sandbox, &work.older)?, "active bo");
    Ok(())
}

// the first line says why the closing stops: the steps it names, the steps that are alike, or both; a step that is named
// and alike is named and comes out in one line that says both.
#[test]
fn the_first_line_says_what_stops_the_closing() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall1 of stones", "Tower1")?;
    let named = open(&sandbox, Some(&mother), OTHER_WHY, "Lumber1")?;
    let closing = closer(&sandbox, &mother, 1, WHY)?;
    let reason = format!("{REASON} {named}");
    let out = close_with(&sandbox, 4, &closing, &reason, &[])?;
    let first = out.stdout.lines().next().unwrap_or_default();
    assert!(
        first.contains("it names live steps of its work") && !first.contains("alike"),
        "{out:?}"
    );
    let line = line_with(&out, &format!("ask {named} |")).ok_or("no ask line")?;
    assert!(
        line.contains("named in the reason") && !line.contains("alike"),
        "{line}"
    );
    let both = work(&sandbox, 2)?;
    let reason = format!("{REASON} {}", both.older);
    let out = close_with(&sandbox, 4, &both.closer, &reason, &[])?;
    let first = out.stdout.lines().next().unwrap_or_default();
    assert!(
        first.contains("names") && !first.contains("alike"),
        "{out:?}"
    );
    assert_eq!(asked_in_order(&out), vec![both.older.clone()], "{out:?}");
    let line = line_with(&out, &format!("ask {} |", both.older)).ok_or("no ask line")?;
    assert!(
        line.contains("named in the reason") && line.contains("alike (7 of 9 words)"),
        "{line}"
    );
    Ok(())
}

// the stop shows three lines at most, the ones that are named first and then the ones that are more alike; the
// others of the work are counted, and they still have to be answered.
#[test]
fn the_stop_asks_first_what_is_named_and_then_what_is_most_alike() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall1 of stones", "Tower1")?;
    let named = open(&sandbox, Some(&mother), "Naming1", "Named1")?;
    let l4 = open(&sandbox, Some(&mother), "alpha zulu tango sierra", "Lima")?;
    let l3 = open(&sandbox, Some(&mother), "india yankee xray", "Hotel")?;
    let l2 = open(&sandbox, Some(&mother), "foxtrot golf zebra", "Echo")?;
    let l1 = open(&sandbox, Some(&mother), "bravo charlie delta", "Alpha")?;
    let why = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima";
    let closing = closer(&sandbox, &mother, 1, why)?;
    keep(
        &sandbox,
        &closing.id,
        "Names1",
        &format!("Pointer1 answers {named}"),
    )?;
    let out = close(&sandbox, 4, &closing, &[])?;
    let first = out.stdout.lines().next().unwrap_or_default();
    assert!(
        first.contains("names") && first.contains("alike"),
        "{out:?}"
    );
    assert_eq!(shown(&out), 3, "{out:?}");
    assert_eq!(
        asked_in_order(&out),
        vec![named.clone(), l1.clone(), l2.clone()],
        "{out:?}"
    );
    assert!(
        out.stdout.lines().any(|line| line == "2 more in the work"),
        "{out:?}"
    );
    let line = line_with(&out, &format!("ask {named} |")).ok_or("no ask line")?;
    assert!(
        line.contains("named in") && !line.contains("alike"),
        "{line}"
    );
    let line = line_with(&out, &format!("ask {l1} |")).ok_or("no ask line")?;
    assert!(
        line.contains("alike (4 of 4 words)") && !line.contains("named"),
        "{line}"
    );
    let line = line_with(&out, &format!("ask {l2} |")).ok_or("no ask line")?;
    assert!(line.contains("alike (3 of 4 words)"), "{line}");
    let answers = ["--keep", &named, "--keep", &l1, "--keep", &l2];
    let again = close(&sandbox, 4, &closing, &answers)?;
    assert_eq!(
        asked_in_order(&again),
        vec![l3.clone(), l4.clone()],
        "{again:?}"
    );
    assert!(!again.stdout.contains("more in the work"), "{again:?}");
    assert!(
        line_with(&again, &format!("ask {l3} |")).is_some_and(|l| l.contains("(2 of 4 words)"))
    );
    assert!(
        line_with(&again, &format!("ask {l4} |")).is_some_and(|l| l.contains("(2 of 5 words)"))
    );
    let all = ["--keep-all"];
    close(&sandbox, 0, &closing, &all)?;
    Ok(())
}

// with the same likeness the oldest comes first, by birth and not by the order of the ids or of the titles.
#[test]
fn with_the_same_likeness_the_oldest_comes_first() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall1 of stones", "Tower1")?;
    let b1 = open(&sandbox, Some(&mother), "romeo zza1 zzb1", "Papa")?;
    let b2 = open(&sandbox, Some(&mother), "sierra zza2 zzb2", "Quebec")?;
    let b3 = open(&sandbox, Some(&mother), "tango zza3 zzb3", "November")?;
    let b4 = open(&sandbox, Some(&mother), "uniform zza4 zzb4", "Oscar")?;
    let why = "november oscar papa quebec romeo sierra tango uniform";
    let closing = closer(&sandbox, &mother, 1, why)?;
    let out = close(&sandbox, 4, &closing, &[])?;
    assert_eq!(
        asked_in_order(&out),
        vec![b1.clone(), b2.clone(), b3.clone()],
        "{out:?}"
    );
    assert!(
        out.stdout.lines().any(|line| line == "1 more in the work"),
        "{out:?}"
    );
    let answers = ["--keep", &b1, "--keep", &b2, "--keep", &b3];
    let again = close(&sandbox, 4, &closing, &answers)?;
    assert_eq!(asked_in_order(&again), vec![b4.clone()], "{again:?}");
    close(&sandbox, 0, &closing, &["--keep-all"])?;
    Ok(())
}
