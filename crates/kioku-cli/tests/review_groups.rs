//! `kioku review`: the first line, the answer when nothing smells wrong, and the memories that say the same, put
//! together in groups with their limit.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{MEMORIES_PATH, language, lines, memory, read};
use tasks::ready;

const NO_LANGUAGE: &str =
    "typos were not looked for: the house has no language (kioku admin language)";

fn hint() -> String {
    format!("  -> {MEMORIES_PATH}")
}

// with nothing to report the answer is one sentence that says what was checked; with no language it does not promise
// typos and a second line says they were not looked for; with `--all` it says which drawers.
#[test]
fn with_nothing_to_report_the_answer_says_what_was_checked() -> TestResult {
    let (sandbox, app) = ready()?;
    let none = read(&sandbox, "ana", 0, &["review"])?;
    assert_eq!(
        lines(&none),
        [
            "nothing smells wrong in drawer home: no duplicates, no ids or numbers that do not exist, no pinned memory without its paper".to_owned(),
            NO_LANGUAGE.to_owned(),
        ]
    );
    language(&sandbox, "english")?;
    let english = read(&sandbox, "ana", 0, &["review"])?;
    assert_eq!(
        english.stdout,
        "nothing smells wrong in drawer home: no duplicates, no typos, no ids or numbers that do not exist, no pinned memory without its paper\n"
    );
    let all = read(&sandbox, "ana", 0, &["review", "--all"])?;
    assert_eq!(
        all.stdout,
        "nothing smells wrong in every drawer except personal and system: no duplicates, no typos, no ids or numbers that do not exist, no pinned memory without its paper\n"
    );
    let in_app = sandbox.kioku(&["review"]).agent("ana").dir(&app).run()?;
    assert!(
        in_app
            .stdout
            .starts_with("nothing smells wrong in drawer app: "),
        "{in_app:?}"
    );
    Ok(())
}

fn many(sandbox: &harness::Sandbox) -> Result<Vec<i64>, Box<dyn std::error::Error>> {
    let mut numbers = Vec::new();
    for _ in 0..8 {
        numbers.push(memory(
            sandbox,
            "ana",
            "",
            "Gutter repair log",
            "Clear the gutter and mend the bracket",
        )?);
    }
    for _ in 0..3 {
        numbers.push(memory(
            sandbox,
            "ana",
            "",
            "Boat shed service",
            "Service the boat shed motor in spring",
        )?);
    }
    numbers.push(memory(
        sandbox,
        "ana",
        "",
        "Rope locker",
        "Ropes hang dry on the second rail",
    )?);
    numbers.push(memory(
        sandbox,
        "ana",
        "",
        "Mooring fee",
        "Pay the mooring fee each January",
    )?);
    numbers.push(memory(
        sandbox,
        "bo",
        "",
        "Mooring fee",
        "Pay the mooring fee each January",
    )?);
    numbers.push(memory(
        sandbox,
        "ana",
        "",
        "qa",
        "a1 a2 a3 a4 a5 a6 a7 a8 a9",
    )?);
    numbers.push(memory(
        sandbox,
        "ana",
        "",
        "qb",
        "a3 a4 a5 a6 a7 a8 a9 b1 b2",
    )?);
    numbers.push(memory(
        sandbox,
        "ana",
        "",
        "qc",
        "a5 a6 a7 a8 a9 b1 b2 c1 c2",
    )?);
    Ok(numbers)
}

// three that say the same are one group with its count, not three pairs; the biggest group comes first and the
// first six numbers are shown; a chain, A like B and B like C, is one group; a lone memory is in none.
#[test]
fn memories_that_say_the_same_come_in_groups_the_biggest_first() -> TestResult {
    let (sandbox, _) = ready()?;
    let n = many(&sandbox)?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    let gutter: Vec<String> = n.iter().take(6).map(|x| format!("#{x}")).collect();
    assert_eq!(
        lines(&out),
        vec![
            "review of drawer home (reads only, changes nothing):".to_owned(),
            "duplicates (4):".to_owned(),
            format!(
                "  {}, ... | Gutter repair log | 8 memories",
                gutter.join(", ")
            ),
            format!(
                "  #{}, #{}, #{} | Boat shed service | 3 memories",
                n[8], n[9], n[10]
            ),
            format!("  #{}, #{}, #{} | qa | 3 memories", n[14], n[15], n[16]),
            format!("  #{}, #{} | Mooring fee | 2 memories", n[12], n[13]),
            hint(),
            NO_LANGUAGE.to_owned(),
        ]
    );
    Ok(())
}

// the limit counts the groups of each section, shows the biggest ones, and the line after them says how many more
// there are and the command that shows them, with the filters the review was run with.
#[test]
fn the_limit_counts_groups_and_says_how_to_see_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    many(&sandbox)?;
    let cut = read(&sandbox, "ana", 0, &["review", "--limit", "2"])?;
    let shown = cut.stdout.lines().filter(|l| l.starts_with("  #")).count();
    assert_eq!(shown, 2, "{cut:?}");
    assert!(
        cut.stdout
            .starts_with("review of drawer home (reads only, changes nothing):\nduplicates (4):\n"),
        "{cut:?}"
    );
    assert!(
        cut.stdout
            .lines()
            .any(|l| l == "  and 2 more: kioku review --limit 4"),
        "{cut:?}"
    );
    let by_drawer = read(
        &sandbox,
        "ana",
        0,
        &["review", "--drawer", "home", "--limit", "3"],
    )?;
    assert!(
        by_drawer
            .stdout
            .lines()
            .any(|l| l == "  and 1 more: kioku review --drawer home --limit 4"),
        "{by_drawer:?}"
    );
    let all = read(&sandbox, "ana", 0, &["review", "--all", "--limit", "1"])?;
    assert!(
        all.stdout
            .lines()
            .any(|l| l == "  and 3 more: kioku review --all --limit 4"),
        "{all:?}"
    );
    Ok(())
}

// a long title is cut to sixty letters and what a person wrote is data; each drawer has its own groups, `--all`
// says the drawer of each line, and the personal drawer is only looked at when it is asked for.
#[test]
fn titles_are_data_and_each_drawer_has_its_own_groups() -> TestResult {
    let (sandbox, _) = ready()?;
    let long = "m".repeat(100);
    let l1 = memory(&sandbox, "ana", "", &long, "Body of the long one")?;
    let l2 = memory(&sandbox, "ana", "", &long, "Body of the long one")?;
    for _ in 0..2 {
        memory(
            &sandbox,
            "ana",
            "",
            "Odd title\nfake | line",
            "Same odd body text here",
        )?;
    }
    let a = memory(
        &sandbox,
        "bo",
        "app",
        "Net mending",
        "Mend the nets on Fridays",
    )?;
    let b = memory(
        &sandbox,
        "bo",
        "app",
        "Net mending",
        "Mend the nets on Fridays",
    )?;
    let p = memory(
        &sandbox,
        "kai",
        "personal",
        "Passport",
        "Renew the passport in March.",
    )?;
    let q = memory(
        &sandbox,
        "kai",
        "personal",
        "Passport",
        "Renew the passport in March.",
    )?;
    let home = read(&sandbox, "ana", 0, &["review"])?;
    assert!(
        home.stdout.contains(&format!(
            "  #{l1}, #{l2} | {}... | 2 memories\n",
            "m".repeat(60)
        )),
        "{home:?}"
    );
    assert!(
        home.stdout
            .contains("| Odd title\\nfake | line | 2 memories"),
        "{home:?}"
    );
    assert!(
        !home.stdout.lines().any(|l| l.starts_with("fake")),
        "{home:?}"
    );
    assert!(!home.stdout.contains("Net mending"), "{home:?}");
    let all = read(&sandbox, "ana", 0, &["review", "--all"])?;
    assert!(
        all.stdout.starts_with(
            "review of every drawer except personal and system (reads only, changes nothing):\n"
        ),
        "{all:?}"
    );
    assert!(
        all.stdout.contains(&format!(
            "  #{a}, #{b} | Net mending | 2 memories | drawer app\n"
        )),
        "{all:?}"
    );
    assert!(
        all.stdout.contains(&format!(
            "  #{l1}, #{l2} | {}... | 2 memories | drawer home\n",
            "m".repeat(60)
        )),
        "{all:?}"
    );
    assert!(!all.stdout.contains("Passport"), "{all:?}");
    let denied = read(&sandbox, "bo", 1, &["review", "--drawer", "personal"])?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    let personal = read(&sandbox, "kai", 0, &["review", "--drawer", "personal"])?;
    assert!(
        personal
            .stdout
            .starts_with("review of drawer personal (reads only, changes nothing):\n"),
        "{personal:?}"
    );
    assert!(
        personal
            .stdout
            .contains(&format!("  #{p}, #{q} | Passport | 2 memories\n")),
        "{personal:?}"
    );
    Ok(())
}
