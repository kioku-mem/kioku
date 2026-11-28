//! The decisions of the line of a rung: only the current ones of kind `decision`, the newest first by the age of the
//! oldest original of their chain, ten at most with the count of the rest, and the count of the other memories.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ladder::{
    decide, decide_on, decision_numbers, lines, lines_with, open_plain, replace, save_kind, show,
};
use tasks::ready;

const OLD: &str = "2020-10-05";

// the age of a decision is the date of its oldest original, not its number and not the day it was relabelled: ten old
// ones relabelled today do not cover a newer one, and the one that does not fit is counted.
#[test]
fn a_relabelled_decision_keeps_the_age_of_its_original() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open_plain(&sandbox, None, "Order one")?;
    let newer = decide(&sandbox, &task, "recnew alpha1", "recbody beta1 gamma1")?;
    for n in 0..10 {
        let old = decide_on(
            &sandbox,
            &task,
            &format!("old{n}a old{n}b"),
            &format!("oldbody{n}a oldbody{n}b"),
            OLD,
        )?;
        replace(
            &sandbox,
            old,
            &[],
            &format!("relab{n}a relab{n}b"),
            &format!("relabbody{n}a relabbody{n}b"),
        )?;
    }
    let out = show(&sandbox, None, Some(&task))?;
    let numbers = decision_numbers(&out);
    assert_eq!(numbers.len(), 10, "{out:?}");
    assert_eq!(numbers.first(), Some(&newer), "{out:?}");
    assert_eq!(
        lines_with(&out, "  1 more decisions: kioku search --task "),
        1
    );
    assert_eq!(lines_with(&out, "old0a"), 0);
    // the ones relabelled keep the day of the original, and between two of the same day the greater number goes first
    assert!(numbers.windows(2).skip(1).all(|pair| pair[0] > pair[1]));
    Ok(())
}

// the age follows a chain of replacements back to the oldest original.
#[test]
fn the_age_follows_the_chain_to_the_oldest_original() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open_plain(&sandbox, None, "Order two")?;
    let first = decide_on(
        &sandbox,
        &task,
        "chain alphaa chain alphab",
        "chainbody alphaa chainbody alphab",
        "2020-10-01",
    )?;
    let middle = decide_on(
        &sandbox,
        &task,
        "midway betaa midway betab",
        "midbody betaa midbody betab",
        "2020-10-03",
    )?;
    let second = replace(
        &sandbox,
        first,
        &[],
        "chain gammaa chain gammab",
        "chainbody gammaa chainbody gammab",
    )?;
    let third = replace(
        &sandbox,
        second,
        &[],
        "chain deltaa chain deltab",
        "chainbody deltaa chainbody deltab",
    )?;
    let out = show(&sandbox, None, Some(&task))?;
    assert_eq!(decision_numbers(&out), vec![middle, third], "{out:?}");
    assert_eq!(lines_with(&out, "chain alphaa"), 0);
    assert_eq!(lines_with(&out, "chain gammaa"), 0);
    Ok(())
}

// a memory born of a merge is as old as the oldest of the memories merged, whether it replaces the oldest or merges it,
// and whichever of them was written first.
#[test]
fn a_merged_decision_is_as_old_as_the_oldest_of_the_merged() -> TestResult {
    let (sandbox, _) = ready()?;
    // (replaced day, merged day, the one between) and the order they are written in
    let cases = [
        ("2020-10-05", "2020-10-01", false),
        ("2020-10-01", "2020-10-05", false),
        ("2020-10-05", "2020-10-01", true),
        ("2020-10-06", "2020-10-02", true),
    ];
    for (n, (replaced_day, merged_day, merged_first)) in cases.into_iter().enumerate() {
        let task = open_plain(&sandbox, None, &format!("Merge{n} case"))?;
        let write = |kind: &str, day: &str, word: &str| {
            decide_on(
                &sandbox,
                &task,
                &format!("{kind}{n} {word}a {kind}{n} {word}b"),
                &format!("{kind}body{n} {word}a {kind}body{n} {word}b"),
                day,
            )
        };
        let (replaced, merged) = if merged_first {
            let merged = write("fusing", merged_day, "second")?;
            (write("fused", replaced_day, "first")?, merged)
        } else {
            let replaced = write("fused", replaced_day, "first")?;
            (replaced, write("fusing", merged_day, "second")?)
        };
        let between = decide_on(
            &sandbox,
            &task,
            &format!("between{n} gammaa"),
            &format!("betweenbody{n} gammaa"),
            "2020-10-03",
        )?;
        let born = replace(
            &sandbox,
            replaced,
            &[merged],
            &format!("born{n} delta{n}"),
            &format!("bornbody{n} delta{n}"),
        )?;
        let out = show(&sandbox, None, Some(&task))?;
        assert_eq!(
            decision_numbers(&out),
            vec![between, born],
            "case {n}: {out:?}"
        );
    }
    Ok(())
}

// only a current decision counts: a replaced one does not show; every other kind is counted apart, a decision that
// hangs from the rung counts, and today's are ordered by their date, the last one first.
#[test]
fn only_current_decisions_show_and_the_other_memories_are_counted() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open_plain(&sandbox, None, "Order five")?;
    let step = open_plain(&sandbox, Some(&work), "Order five step")?;
    let first = decide(&sandbox, &work, "firsta alphaa", "firstbody alphaa")?;
    let second = decide(&sandbox, &step, "secondb betaa", "secondbody betaa")?;
    let gone = decide(&sandbox, &step, "thirdc gammaa", "thirdbody gammaa")?;
    replace(&sandbox, gone, &[], "fourthd deltaa", "fourthbody deltaa")?;
    save_kind(
        &sandbox,
        &step,
        "lesson",
        "fifth epsilona",
        "fifthbody epsilona",
    )?;
    save_kind(
        &sandbox,
        &work,
        "knowledge",
        "sixth zetaa",
        "sixthbody zetaa",
    )?;
    let out = show(&sandbox, None, Some(&step))?;
    let numbers = decision_numbers(&out);
    assert_eq!(numbers.len(), 3, "{out:?}");
    assert!(numbers.contains(&first) && numbers.contains(&second));
    assert!(!numbers.contains(&gone));
    assert_eq!(lines_with(&out, "thirdc gammaa"), 0);
    assert_eq!(
        lines_with(&out, "other memories in this line: 2 | kioku show "),
        1,
        "{out:?}"
    );
    let alone = open_plain(&sandbox, None, "Order six")?;
    save_kind(
        &sandbox,
        &alone,
        "lesson",
        "only seventha",
        "onlybody seventha",
    )?;
    let none = show(&sandbox, None, Some(&alone))?;
    assert_eq!(lines_with(&none, "decisions: none"), 1);
    assert_eq!(lines_with(&none, "other memories in this line: 1 | "), 1);
    Ok(())
}

// ten decisions are shown with nothing said about the rest, and with thirteen the three that do not fit are counted.
#[test]
fn ten_decisions_at_most_and_the_rest_counted() -> TestResult {
    let (sandbox, _) = ready()?;
    let exact = open_plain(&sandbox, None, "Exactly ten")?;
    for n in 0..10 {
        decide(
            &sandbox,
            &exact,
            &format!("v{n}a v{n}b"),
            &format!("v{n}c v{n}d v{n}e"),
        )?;
    }
    let out = show(&sandbox, None, Some(&exact))?;
    assert_eq!(decision_numbers(&out).len(), 10);
    assert_eq!(lines_with(&out, "more decisions"), 0);
    let many = open_plain(&sandbox, None, "Thirteen")?;
    for n in 0..13 {
        decide(
            &sandbox,
            &many,
            &format!("w{n}a w{n}b"),
            &format!("w{n}c w{n}d w{n}e"),
        )?;
    }
    let out = show(&sandbox, None, Some(&many))?;
    assert_eq!(decision_numbers(&out).len(), 10);
    assert_eq!(
        lines_with(
            &out,
            &format!("  3 more decisions: kioku search --task {many} <words>")
        ),
        1
    );
    Ok(())
}

// sixty steps are listed, the others are counted, the rung comes apart when it does not fit, and a full ladder is at
// most a hundred lines; with exactly sixty nothing is said to be missing.
#[test]
fn sixty_steps_at_most_and_the_rung_is_shown_when_it_does_not_fit() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open_plain(&sandbox, None, "Fit the whole")?;
    let mut steps = Vec::new();
    for n in 1..=62 {
        steps.push(open_plain(&sandbox, Some(&work), &format!("Rung r{n:03}"))?);
    }
    let last = steps.last().cloned().unwrap_or_default();
    for n in 0..13 {
        decide(
            &sandbox,
            &last,
            &format!("x{n}a x{n}b"),
            &format!("x{n}c x{n}d x{n}e"),
        )?;
    }
    sessions::said_in(&sandbox, "ana", "s1", 0, &["take", &last])?;
    let out = show(&sandbox, Some("s1"), None)?;
    let listed = lines(&out)
        .into_iter()
        .filter(|line| line.starts_with("  home-"))
        .count();
    assert_eq!(listed, 61, "{out:?}");
    assert_eq!(
        lines_with(&out, &format!("  2 more rungs: kioku show {work}")),
        1
    );
    assert_eq!(lines_with(&out, "Rung r060"), 1);
    assert_eq!(lines_with(&out, "Rung r061"), 0);
    assert_eq!(
        lines_with(
            &out,
            &format!("  {last} | active | Rung r062 | held by ana <- here")
        ),
        1
    );
    assert_eq!(lines_with(&out, "<- here"), 1);
    assert!(lines(&out).len() <= 100, "{}", lines(&out).len());
    let few = open_plain(&sandbox, None, "Exactly sixty")?;
    for n in 1..=60 {
        open_plain(&sandbox, Some(&few), &format!("Sixty s{n:03}"))?;
    }
    let out = show(&sandbox, None, Some(&few))?;
    assert_eq!(lines_with(&out, "more rungs"), 0);
    assert_eq!(lines_with(&out, "Sixty s060"), 1);
    Ok(())
}

// a chain of tasks that is very long does not hang the command and has no depth at which it fails: the work is the
// top, and what hangs from the rung counts all the way down.
#[test]
fn a_long_chain_is_walked_up_and_down() -> TestResult {
    let (sandbox, _) = ready()?;
    let top = open_plain(&sandbox, None, "Top of a long chain")?;
    let mut current = top.clone();
    let mut ids = vec![top.clone()];
    for n in 1..=150 {
        current = open_plain(&sandbox, Some(&current), &format!("Chain l{n:03}"))?;
        ids.push(current.clone());
    }
    decide(&sandbox, &top, "Top ruling", "Held at the top")?;
    decide(&sandbox, &current, "Lowest verdict", "Kept beneath all")?;
    let middle = ids.get(75).cloned().unwrap_or_default();
    let out = show(&sandbox, None, Some(&middle))?;
    assert_eq!(
        lines_with(&out, &format!("ladder {middle} | work {top} | given")),
        1
    );
    assert_eq!(lines_with(&out, "Top ruling"), 1);
    assert_eq!(lines_with(&out, "Lowest verdict"), 1);
    let bottom = show(&sandbox, None, Some(&current))?;
    assert_eq!(
        lines_with(&bottom, &format!("work {top} | Top of a long chain")),
        1
    );
    Ok(())
}
