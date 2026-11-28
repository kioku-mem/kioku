//! `kioku review` and the typos: a word that sits in one or two memories of a drawer and is a key or two away from a
//! word that sits in three or more, which is not the same word in another form. Only a house with a language looks.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use looks::{language, memory, read, section};
use tasks::ready;

/// Three memories for each of the common words; their other words are all different.
fn common_words(sandbox: &Sandbox) -> TestResult {
    let sets = [
        (
            "Foundry log",
            [
                "Foundry crew casts metal at dawn",
                "The foundry crew cleans the molds",
                "Foundry crew oils the cranes",
            ],
        ),
        (
            "Furnace test",
            [
                "Furnace burns coal evenly",
                "The furnace takes an hour to heat",
                "Furnace ash goes in the bin",
            ],
        ),
        (
            "Door note",
            [
                "Oil the hinges every month",
                "Check the hinges after storms",
                "Replace the hinges when bent",
            ],
        ),
        (
            "Gate rule",
            [
                "Gate stays shut at night",
                "The gate has a bell",
                "Gate paint is green",
            ],
        ),
        (
            "Shed hours",
            [
                "Shed closed at six",
                "The barn is closed on Sunday",
                "Loft closed in winter",
            ],
        ),
        (
            "Garden note",
            [
                "The garden needs water",
                "Garden paths are muddy",
                "Plant roses in the garden",
            ],
        ),
    ];
    for (title, bodies) in sets {
        for (at, body) in bodies.iter().enumerate() {
            memory(sandbox, "ana", "", &format!("{title} {at}"), body)?;
        }
    }
    Ok(())
}

// a rare word near a common one is a typo, with the memories it is in and the way to fix it by the lowest of them: a
// memory of the caller is replaced, one of another agent is adopted first and the copy replaced. A plural, the form of
// a verb, a short word and a real word two keys away from a short one are not typos.
#[test]
fn a_rare_word_near_a_common_one_is_a_typo_and_the_others_are_not() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    common_words(&sandbox)?;
    let m1 = memory(
        &sandbox,
        "ana",
        "",
        "Casting memo",
        "The foudry needs a new hoist",
    )?;
    let m2 = memory(
        &sandbox,
        "ana",
        "",
        "Pouring memo",
        "Ask who repairs the foudry roof",
    )?;
    let b1 = memory(
        &sandbox,
        "bo",
        "",
        "Heat memo",
        "The frunace is hot at noon",
    )?;
    memory(&sandbox, "ana", "", "Spare part", "One hinge is in the box")?;
    memory(
        &sandbox,
        "ana",
        "",
        "Rule of the latch",
        "Everyone closes the latch",
    )?;
    memory(&sandbox, "ana", "", "Odd word", "The gote is blue")?;
    memory(&sandbox, "ana", "", "Goose", "The gander honks loudly")?;
    let mine = read(&sandbox, "ana", 0, &["review"])?;
    assert_eq!(
        section(&mine, "typos"),
        [
            format!(
                "\"foudry\" in #{m1}, #{m2} (2 times) looks like \"foundry\" (3 times) | fix: kioku supersede {m1} --reason <why> -- <title> <text>"
            ),
            format!(
                "\"frunace\" in #{b1} (1 time) looks like \"furnace\" (3 times) | fix: kioku adopt {b1}, then replace your copy: kioku supersede <copy> --reason <why> -- <title> <text>"
            ),
        ]
    );
    assert!(mine.stdout.contains("\ntypos (2):\n"), "{mine:?}");
    for word in ["hinge", "closes", "gote", "gander"] {
        assert!(
            !mine.stdout.contains(&format!("\"{word}\"")),
            "{word}: {mine:?}"
        );
    }
    let theirs = read(&sandbox, "bo", 0, &["review"])?;
    assert_eq!(
        section(&theirs, "typos"),
        [
            format!(
                "\"foudry\" in #{m1}, #{m2} (2 times) looks like \"foundry\" (3 times) | fix: kioku adopt {m1}, then replace your copy: kioku supersede <copy> --reason <why> -- <title> <text>"
            ),
            format!(
                "\"frunace\" in #{b1} (1 time) looks like \"furnace\" (3 times) | fix: kioku supersede {b1} --reason <why> -- <title> <text>"
            ),
        ]
    );
    Ok(())
}

// the limit cuts the typos and says how many more there are; each drawer counts its own words, so a word that is
// common in one drawer does not make a rare word of another a typo; with `--all` each line says its drawer.
#[test]
fn the_limit_cuts_the_typos_and_each_drawer_counts_its_own_words() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    common_words(&sandbox)?;
    let m1 = memory(
        &sandbox,
        "ana",
        "",
        "Casting memo",
        "The foudry needs a new hoist",
    )?;
    memory(
        &sandbox,
        "ana",
        "",
        "Heat memo",
        "The frunace is hot at noon",
    )?;
    let cut = read(&sandbox, "ana", 0, &["review", "--limit", "1"])?;
    assert_eq!(section(&cut, "typos").len(), 2, "{cut:?}");
    assert!(
        cut.stdout
            .contains(&format!("\"foudry\" in #{m1} (1 time)")),
        "{cut:?}"
    );
    assert!(
        cut.stdout
            .lines()
            .any(|l| l == "  and 1 more: kioku review --limit 2"),
        "{cut:?}"
    );
    for i in 1..=3 {
        memory(
            &sandbox,
            "bo",
            "app",
            &format!("Boatyard {i}"),
            "The boatyard opens early",
        )?;
    }
    memory(&sandbox, "ana", "", "Slip repairs", "The boatyrad is quiet")?;
    let all = read(&sandbox, "ana", 0, &["review", "--all"])?;
    assert!(!all.stdout.contains("boatyrad"), "{all:?}");
    assert!(all.stdout.contains(&format!("\"foudry\" in #{m1} (1 time) looks like \"foundry\" (3 times) | fix: kioku supersede {m1} --reason <why> -- <title> <text> | drawer home")), "{all:?}");
    Ok(())
}

// with no language the typos are not looked for, and the answer says so on its last line, with or without sections.
#[test]
fn with_no_language_the_typos_are_not_looked_for_and_the_answer_says_so() -> TestResult {
    let (sandbox, _) = ready()?;
    common_words(&sandbox)?;
    memory(
        &sandbox,
        "ana",
        "",
        "Casting memo",
        "The foudry needs a new hoist",
    )?;
    memory(
        &sandbox,
        "ana",
        "",
        "Pouring memo",
        "Ask who repairs the foudry roof",
    )?;
    memory(
        &sandbox,
        "ana",
        "",
        "Net mending",
        "Mend the nets on Fridays",
    )?;
    memory(
        &sandbox,
        "bo",
        "",
        "Net mending",
        "Mend the nets on Fridays",
    )?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    assert!(!out.stdout.contains("typos ("), "{out:?}");
    assert!(!out.stdout.contains("foudry"), "{out:?}");
    assert!(out.stdout.contains("\nduplicates (1):\n"), "{out:?}");
    assert_eq!(
        out.stdout.lines().last(),
        Some("typos were not looked for: the house has no language (kioku admin language)")
    );
    Ok(())
}
