//! The floors of the door of `kioku save --task`: a current memory of the task stops a save from 0.35 of the words of
//! the shorter text, and the rest of the drawer only from 0.7. The floor itself stops. Words are counted with whole
//! numbers, over the shorter text. The answer shows the three closest and counts the rest. The words here are invented,
//! so the counts are the same with a language and without it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/saves.rs"]
mod saves;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use saves::{everything, language, memory_lines, passes, save, saved, stopped, w};
use tasks::{count, open, ready, said};

// each floor is checked without a language and with one, since the words are the same for both.
fn both(check: fn(&Sandbox) -> TestResult) -> TestResult {
    for value in ["none", "english", "spanish"] {
        let (sandbox, _) = ready()?;
        language(&sandbox, value)?;
        check(&sandbox)?;
    }
    Ok(())
}

// 7 of 20 words in its own task is 0.35 exactly, and it stops; 7 of 21 is less, and it goes in.
#[test]
fn the_floor_of_the_task_is_exactly_seven_of_twenty() -> TestResult {
    both(|sandbox| {
        let task = open(sandbox, "ana", "Alpha roof")?;
        let first = saved(
            sandbox,
            "ana",
            &task,
            &[],
            "vo1",
            &format!("{} {}", w("ka", 1, 7), w("kv", 1, 12)),
        )?;
        let out = stopped(
            sandbox,
            "ana",
            &task,
            "nu1",
            &format!("{} {}", w("ka", 1, 7), w("kn", 1, 12)),
        )?;
        assert!(
            out.stdout.contains(&format!("correct #{first}?")),
            "{out:?}"
        );
        let other = open(sandbox, "ana", "Beta stove")?;
        saved(
            sandbox,
            "ana",
            &other,
            &[],
            "vo2",
            &format!("{} {}", w("ke", 1, 7), w("kf", 1, 13)),
        )?;
        passes(
            sandbox,
            "ana",
            &other,
            "nu2",
            &format!("{} {}", w("ke", 1, 7), w("kg", 1, 13)),
        )?;
        Ok(())
    })
}

// 7 of 10 in another task of the drawer is 0.7 exactly, and it stops, saying in which task the memory lives; 13 of 20
// is 0.65, and it goes in.
#[test]
fn the_floor_of_the_rest_of_the_drawer_is_exactly_seven_of_ten() -> TestResult {
    both(|sandbox| {
        let task = open(sandbox, "ana", "Gamma pipe")?;
        let other = open(sandbox, "ana", "Delta wall")?;
        let theirs = saved(
            sandbox,
            "ana",
            &other,
            &[],
            "vo3",
            &format!("{} {}", w("kb", 1, 7), w("ku", 1, 2)),
        )?;
        let out = stopped(
            sandbox,
            "ana",
            &task,
            "nu3",
            &format!("{} {}", w("kb", 1, 7), w("km", 1, 2)),
        )?;
        assert!(
            out.stdout.contains(&format!("correct #{theirs}?")),
            "{out:?}"
        );
        assert!(out.stdout.contains(&format!("| in {other}")), "{out:?}");
        let third = open(sandbox, "ana", "Epsilon fan")?;
        let fourth = open(sandbox, "ana", "Zeta lamp")?;
        saved(
            sandbox,
            "ana",
            &fourth,
            &[],
            "vo4",
            &format!("{} {}", w("kh", 1, 13), w("ki", 1, 6)),
        )?;
        passes(
            sandbox,
            "ana",
            &third,
            "nu4",
            &format!("{} {}", w("kh", 1, 13), w("kj", 1, 6)),
        )?;
        Ok(())
    })
}

// the words are counted over the shorter text: 2 of 4 is half, which stops in the task of the memory and goes in from
// another task.
#[test]
fn the_shorter_text_is_the_one_whose_words_are_counted() -> TestResult {
    both(|sandbox| {
        let task = open(sandbox, "ana", "Eta kiln")?;
        let other = open(sandbox, "ana", "Theta oven")?;
        saved(sandbox, "ana", &other, &[], "vo5", &w("kc", 1, 29))?;
        passes(sandbox, "ana", &task, "nu5", "kc01 kc02 ks01")?;
        let own = open(sandbox, "ana", "Iota sink")?;
        let first = saved(sandbox, "ana", &own, &[], "vo6", &w("kd", 1, 29))?;
        let out = stopped(sandbox, "ana", &own, "nu6", "kd01 kd02 ks02")?;
        assert!(
            out.stdout.contains(&format!("correct #{first}?")),
            "{out:?}"
        );
        Ok(())
    })
}

// a text without any word is like nothing, not even a text that has none either.
#[test]
fn a_text_without_words_is_like_nothing() -> TestResult {
    both(|sandbox| {
        let task = open(sandbox, "ana", "Kappa rug")?;
        saved(sandbox, "ana", &task, &[], "...", "!!!")?;
        passes(sandbox, "ana", &task, "...", "!!!")?;
        saved(sandbox, "ana", &task, &[], "Lambda boiler", &w("kq", 1, 6))?;
        passes(sandbox, "ana", &task, "...", "!!!")?;
        Ok(())
    })
}

// the answer shows the three closest, tells how many more are alike (those of the task and those of the rest of the
// drawer), points at the task, and counts neither what is not alike nor a jot.
#[test]
fn the_answer_shows_three_and_counts_the_rest() -> TestResult {
    both(|sandbox| {
        let task = open(sandbox, "ana", "Lambda boiler")?;
        let other = open(sandbox, "ana", "Mu burner")?;
        let one = saved(sandbox, "ana", &task, &[], "bp0", &w("kw", 1, 9))?;
        let two = saved(sandbox, "ana", &task, &["--new"], "bp0", &w("kw", 1, 9))?;
        let three = saved(sandbox, "ana", &task, &["--new"], "bp0", &w("kw", 1, 9))?;
        let half = saved(
            sandbox,
            "ana",
            &task,
            &["--new"],
            "bq0",
            &format!("{} {}", w("kw", 1, 5), w("kz", 1, 4)),
        )?;
        let near = saved(
            sandbox,
            "ana",
            &other,
            &["--new"],
            "bp0",
            &format!("{} kz11", w("kw", 1, 7)),
        )?;
        said(
            sandbox,
            "ana",
            0,
            &["jot", "--task", &task, &format!("bp0 {}", w("kw", 1, 9))],
        )?;
        let out = stopped(sandbox, "ana", &task, "bp0", &w("kw", 1, 9))?;
        let lines = memory_lines(&out);
        assert_eq!(lines.len(), 3, "{out:?}");
        for number in [one, two, three] {
            assert!(
                out.stdout.contains(&format!("correct #{number}?")),
                "{out:?}"
            );
        }
        for number in [half, near] {
            assert!(
                !out.stdout.contains(&format!("correct #{number}?")),
                "{out:?}"
            );
        }
        assert!(
            out.stdout.contains(&format!(
                "  ... and 2 more look alike (see the task with `kioku show {task}`)\n"
            )),
            "{out:?}"
        );
        Ok(())
    })
}

// the closest come first; with the same likeness the ones of the task come before the others, and then the newest.
#[test]
fn the_closest_come_first_then_the_task_then_the_newest() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Nu sluice")?;
    let other = open(&sandbox, "ana", "Xi tap")?;
    let words = w("kr", 1, 10);
    let first = saved(&sandbox, "ana", &task, &[], "kr0", &words)?;
    let elsewhere = saved(&sandbox, "ana", &other, &["--new"], "kr0", &words)?;
    let second = saved(&sandbox, "ana", &task, &["--new"], "kr0", &words)?;
    // the newest of all, and alike, but less than the others: 9 of the 11 words of what is saved
    let lower = saved(
        &sandbox,
        "ana",
        &task,
        &["--new"],
        "kr0",
        &format!("{} {}", w("kr", 1, 8), w("kz", 1, 4)),
    )?;
    let out = stopped(&sandbox, "ana", &task, "kr0", &words)?;
    let numbers: Vec<String> = memory_lines(&out)
        .iter()
        .filter_map(|line| line.strip_prefix("  does it correct #"))
        .filter_map(|rest| rest.split('?').next())
        .map(str::to_owned)
        .collect();
    assert_eq!(
        numbers,
        [second.to_string(), first.to_string(), elsewhere.to_string()],
        "{out:?}"
    );
    assert!(out.stdout.contains("and 1 more"), "{out:?}");
    assert!(
        !out.stdout.contains(&format!("correct #{lower}?")),
        "{out:?}"
    );
    Ok(())
}

// the rest of the drawer only counts when it is nearly the same: 0.65 and 0.5 go in, 0.7 stops; a loose memory is
// named as loose, one of another task with its task.
#[test]
fn the_rest_of_the_drawer_names_loose_memories_and_other_tasks() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Omicron lid")?;
    let other = open(&sandbox, "ana", "Pi bench")?;
    let loose = said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "--", "ks0", &w("ks", 1, 9)],
    )?;
    assert!(loose.stdout.contains("loose"), "{loose:?}");
    let elsewhere = saved(&sandbox, "ana", &other, &["--new"], "kt0", &w("kt", 1, 9))?;
    let out = stopped(&sandbox, "ana", &task, "ks0", &w("ks", 1, 9))?;
    assert!(out.stdout.contains("| loose in the drawer"), "{out:?}");
    assert!(!out.stdout.contains(&format!("| in {other}")), "{out:?}");
    let out = stopped(&sandbox, "ana", &task, "kt0", &w("kt", 1, 9))?;
    assert!(
        out.stdout
            .contains(&format!("correct #{elsewhere}? | yours")),
        "{out:?}"
    );
    assert!(out.stdout.contains(&format!("| in {other}")), "{out:?}");
    assert!(!out.stdout.contains("loose in the drawer"), "{out:?}");
    Ok(())
}

// a jot is not a memory: a jot alike to what is saved does not stop it.
#[test]
fn a_jot_does_not_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Rho shed")?;
    said(
        &sandbox,
        "ana",
        0,
        &["jot", "--task", &task, &format!("rj0 {}", w("rj", 1, 9))],
    )?;
    passes(&sandbox, "ana", &task, "rj0", &w("rj", 1, 9))?;
    Ok(())
}

// the stop leaves the setting, the memories, the events and the index as they were, and a save that goes in writes
// exactly one memory.
#[test]
fn a_stop_writes_nothing_and_a_pass_writes_one_memory() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Sigma gate")?;
    saved(&sandbox, "ana", &task, &[], "sg0", &w("sg", 1, 9))?;
    let before = everything(&sandbox)?;
    let out = save(&sandbox, "ana", &task, &[], "sg0", &w("sg", 1, 9))?;
    assert_eq!(out.code, 4, "{out:?}");
    assert_eq!(everything(&sandbox)?, before);
    let rows = count(&sandbox, "SELECT count(*) FROM memory")?;
    passes(&sandbox, "ana", &task, "tt0", &w("tt", 1, 9))?;
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, rows + 1);
    Ok(())
}
