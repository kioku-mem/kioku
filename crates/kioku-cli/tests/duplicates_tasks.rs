//! `kioku duplicates --tasks`: the live tasks of a drawer whose titles are alike, wherever they hang, the order and
//! the lines they come in, and the hole that is left for the vector.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{TASKS_PATH, lines, read, task};
use tasks::{ready, said};

// tasks come as pairs, the one opened first on the left, even when they hang from other tasks; more than half of the
// shorter title has to be shared, and half exactly does not count. The last line says how to close one of the pair.
#[test]
fn alike_tasks_come_as_pairs_whatever_they_hang_from() -> TestResult {
    let (sandbox, _) = ready()?;
    let net = task(&sandbox, "ana", "", "", "Paint the net shed")?;
    let herb = task(&sandbox, "ana", "", "", "Weed the herb bed")?;
    let c1 = task(&sandbox, "ana", "", &net, "Mend the harbor gate")?;
    let c2 = task(&sandbox, "ana", "", &herb, "Mend the harbor gate")?;
    let t3 = task(&sandbox, "ana", "", "", "Mend the harbor gates")?;
    let h1 = task(&sandbox, "ana", "", "", "Sweep the old loft")?;
    let h2 = task(&sandbox, "ana", "", "", "Sweep the dusty attic")?;
    let r1 = task(&sandbox, "ana", "", "", "Oil door hinge")?;
    let r2 = task(&sandbox, "ana", "", "", "Oil door lock tonight")?;
    let out = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert_eq!(
        lines(&out),
        [
            "pairs of alike tasks: 4 in drawer home, by words".to_owned(),
            format!("{c1} ~ {c2} | 100 % | Mend the harbor gate | Mend the harbor gate"),
            format!("{c1} ~ {t3} | 75 % | Mend the harbor gate | Mend the harbor gates"),
            format!("{c2} ~ {t3} | 75 % | Mend the harbor gate | Mend the harbor gates"),
            format!("{r1} ~ {r2} | 66 % | Oil door hinge | Oil door lock tonight"),
            TASKS_PATH.to_owned(),
        ]
    );
    for left_out in [&net, &herb, &h1, &h2] {
        assert!(!out.stdout.contains(left_out.as_str()), "{out:?}");
    }
    Ok(())
}

// a closed task does not count, memories are not mixed with tasks, and the way the answer gives to close one of a
// pair works.
#[test]
fn closed_tasks_and_memories_do_not_count_and_closing_one_ends_the_pair() -> TestResult {
    let (sandbox, _) = ready()?;
    let k1 = task(&sandbox, "ana", "", "", "Clear the cellar drain")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &k1, "--abandoned", "--reason", "Not needed"],
    )?;
    let k2 = task(&sandbox, "ana", "", "", "Clear the cellar drain")?;
    let a = task(&sandbox, "ana", "", "", "Stack the barrels")?;
    let b = task(&sandbox, "ana", "", "", "Stack the barrel")?;
    looks::memory(
        &sandbox,
        "ana",
        "",
        "Harbor gate latch",
        "It sticks when it rains.",
    )?;
    looks::memory(
        &sandbox,
        "bo",
        "",
        "Harbor gate latch",
        "It sticks when it rains.",
    )?;
    let out = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert!(
        out.stdout
            .starts_with("pairs of alike tasks: 1 in drawer home, by words\n")
    );
    assert!(
        out.stdout.contains(&format!("{a} ~ {b} | 66 % ")),
        "{out:?}"
    );
    assert!(
        !out.stdout.contains(&k1) && !out.stdout.contains(&k2),
        "{out:?}"
    );
    said(
        &sandbox,
        "ana",
        0,
        &["close", &b, "--abandoned", "--reason", "Same as the first"],
    )?;
    let after = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert_eq!(
        after.stdout,
        "pairs of alike tasks: none in drawer home, by words\n"
    );
    Ok(())
}

// each drawer has its own tasks, `--all` leaves the personal drawer out and says the drawer of each pair, and the
// limit leaves the way to see the rest with the same options.
#[test]
fn drawers_the_personal_one_and_the_limit() -> TestResult {
    let (sandbox, _) = ready()?;
    let one = task(&sandbox, "ana", "", "", "Mend the harbor gate")?;
    let two = task(&sandbox, "ana", "", "", "Mend the harbor gates")?;
    let other = task(&sandbox, "ana", "app", "", "Mend the harbor gate")?;
    let p1 = task(&sandbox, "kai", "personal", "", "Plan the trip")?;
    let p2 = task(&sandbox, "kai", "personal", "", "Plan the trips")?;
    let all = read(&sandbox, "ana", 0, &["duplicates", "--tasks", "--all"])?;
    assert_eq!(
        lines(&all).get(..2),
        Some(
            &[
                "pairs of alike tasks: 1 in every drawer, by words".to_owned(),
                format!(
                    "{one} ~ {two} | 75 % | Mend the harbor gate | Mend the harbor gates | drawer home"
                ),
            ][..]
        )
    );
    for left_out in [&other, &p1, &p2] {
        assert!(!all.stdout.contains(left_out.as_str()), "{all:?}");
    }
    let denied = read(
        &sandbox,
        "bo",
        1,
        &["duplicates", "--tasks", "--drawer", "personal"],
    )?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    let personal = read(
        &sandbox,
        "kai",
        0,
        &["duplicates", "--tasks", "--drawer", "personal"],
    )?;
    assert!(
        personal.stdout.contains(&format!("{p1} ~ {p2} | 66 % ")),
        "{personal:?}"
    );
    task(&sandbox, "ana", "", "", "Sort the permits")?;
    task(&sandbox, "ana", "", "", "Sort the permit")?;
    let cut = read(
        &sandbox,
        "ana",
        0,
        &["duplicates", "--tasks", "--limit", "1"],
    )?;
    assert!(cut.stdout.contains(&format!("{one} ~ {two} ")), "{cut:?}");
    assert!(
        cut.stdout
            .lines()
            .any(|l| l == "and 1 more: kioku duplicates --tasks --limit 2"),
        "{cut:?}"
    );
    let drawn = read(
        &sandbox,
        "ana",
        0,
        &["duplicates", "--tasks", "--drawer", "home", "--limit", "1"],
    )?;
    assert!(
        drawn
            .stdout
            .lines()
            .any(|l| l == "and 1 more: kioku duplicates --tasks --drawer home --limit 2"),
        "{drawn:?}"
    );
    Ok(())
}

// what a person wrote in a title is data: a line break does not start another line.
#[test]
fn a_title_with_a_line_break_stays_in_its_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let one = task(&sandbox, "ana", "", "", "Stack the barrels")?;
    task(&sandbox, "ana", "", "", "Stack the barrel")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &one,
            "--title",
            "Stack the barrels\nfake | line",
            "--reason",
            "Odd title",
        ],
    )?;
    let out = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert!(
        out.stdout.contains("Stack the barrels\\nfake | line"),
        "{out:?}"
    );
    assert!(
        !out.stdout.lines().any(|l| l.starts_with("fake")),
        "{out:?}"
    );
    Ok(())
}

// `--by words` is the only way of comparing: any other value, `vector` too, is refused and names words.
#[test]
fn by_vector_is_a_hole_that_says_words_is_what_there_is() -> TestResult {
    let (sandbox, _) = ready()?;
    task(&sandbox, "ana", "", "", "Stack the barrels")?;
    task(&sandbox, "ana", "", "", "Stack the barrel")?;
    for args in [
        vec!["duplicates", "--tasks", "--by", "vector"],
        vec!["duplicates", "--by", "vector"],
    ] {
        let out = read(&sandbox, "ana", 2, &args)?;
        assert!(
            out.stderr.contains("vector") && out.stderr.contains("words"),
            "{out:?}"
        );
    }
    let other = read(&sandbox, "ana", 2, &["duplicates", "--by", "colors"])?;
    assert!(other.stderr.contains("words"), "{other:?}");
    let empty = read(&sandbox, "ana", 2, &["duplicates", "--by"])?;
    assert!(empty.stderr.contains("--by"), "{empty:?}");
    let words = read(
        &sandbox,
        "ana",
        0,
        &["duplicates", "--tasks", "--by", "words"],
    )?;
    assert!(
        words
            .stdout
            .starts_with("pairs of alike tasks: 1 in drawer home, by words"),
        "{words:?}"
    );
    let on_review = read(&sandbox, "ana", 2, &["review", "--by", "words"])?;
    assert!(on_review.stderr.contains("--by"), "{on_review:?}");
    Ok(())
}
