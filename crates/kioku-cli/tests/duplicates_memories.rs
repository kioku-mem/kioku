//! `kioku duplicates` for memories: the pairs of current memories of a drawer that say the same, the order and the
//! lines they come in, the limit, and what the answer says about how to merge them.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{MEMORIES_PATH, lines, memory, pair, read};
use tasks::{ready, said};

const LATCH: &str = "The latch of the harbor gate sticks when it rains.";

// two memories that say the same come as a pair with their share, the lower number first, the one that is different
// stays out, and the last line says how to merge the pair.
#[test]
fn two_memories_that_say_the_same_come_as_a_pair_with_the_way_to_merge_them() -> TestResult {
    let (sandbox, _) = ready()?;
    let one = memory(&sandbox, "ana", "", "Harbor gate latch", LATCH)?;
    let two = memory(
        &sandbox,
        "bo",
        "",
        "harbor gate latch",
        "the latch of the harbor gate sticks when it rains",
    )?;
    let other = memory(
        &sandbox,
        "ana",
        "",
        "Pump valve",
        "The pump valve leaks at night.",
    )?;
    let out = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert_eq!(
        lines(&out),
        [
            "pairs of alike memories: 1 in drawer home, by words".to_owned(),
            format!("#{one} ~ #{two} | 100 % | Harbor gate latch | harbor gate latch"),
            MEMORIES_PATH.to_owned(),
        ]
    );
    assert!(!out.stdout.contains(&format!("#{other}")), "{out:?}");
    Ok(())
}

// with no pair the answer says none, with code 0 and nothing else.
#[test]
fn with_no_pair_the_answer_says_none() -> TestResult {
    let (sandbox, _) = ready()?;
    memory(&sandbox, "ana", "app", "Harbor gate latch", LATCH)?;
    let out = read(&sandbox, "ana", 0, &["duplicates", "--drawer", "app"])?;
    assert_eq!(
        out.stdout,
        "pairs of alike memories: none in drawer app, by words\n"
    );
    Ok(())
}

// seven of ten words is exactly 0.7 of the shorter text and counts; six of ten does not. Two titles with the same
// words are alike whatever their bodies say, with 100.
#[test]
fn seven_words_of_ten_count_and_six_do_not_and_the_same_title_is_alike() -> TestResult {
    let (sandbox, _) = ready()?;
    let ten_one = memory(&sandbox, "ana", "", "xa", "k1 k2 k3 k4 k5 k6 k7 k8 k9")?;
    let ten_two = memory(&sandbox, "ana", "", "ya", "k1 k2 k3 k4 k5 k6 k7 yb yc")?;
    let six = memory(&sandbox, "ana", "", "za", "k1 k2 k3 k4 k5 k6 zb zc zd")?;
    let drain = memory(
        &sandbox,
        "ana",
        "",
        "Drain the cellar",
        "alpha beta gamma delta epsilon zeta eta theta",
    )?;
    let cellar = memory(
        &sandbox,
        "ana",
        "",
        "cellar drain the",
        "one two three four five six seven eight nine ten",
    )?;
    let out = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert_eq!(
        lines(&out).get(..3),
        Some(
            &[
                "pairs of alike memories: 2 in drawer home, by words".to_owned(),
                format!("#{drain} ~ #{cellar} | 100 % | Drain the cellar | cellar drain the"),
                format!("#{ten_one} ~ #{ten_two} | 70 % | xa | ya"),
            ][..]
        )
    );
    assert!(!out.stdout.contains(&format!("#{six}")), "{out:?}");
    Ok(())
}

// a memory that was replaced does not count and neither does its partner, which is left alone.
#[test]
fn a_replaced_memory_and_its_partner_do_not_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let (one, two) = pair(&sandbox, "", "Boat shed key", "The key hangs by the door.")?;
    let inside = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert!(inside.stdout.contains(&format!("#{one} ~ #{two} | 100 %")));
    let replace = ["supersede", &one.to_string(), "--reason", "Newer"];
    let mut args = replace.to_vec();
    args.extend(["--", "Boat shed lock", "The lock is rusty."]);
    said(&sandbox, "ana", 0, &args)?;
    let after = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert_eq!(
        after.stdout,
        "pairs of alike memories: none in drawer home, by words\n"
    );
    Ok(())
}

// each drawer has its own memories, with `--all` the pairs say their drawer, and the personal drawer is not in `--all`
// and is looked at when it is asked for by name, by anyone who may read it.
#[test]
fn each_drawer_has_its_own_memories_and_the_personal_one_is_asked_for_by_name() -> TestResult {
    let (sandbox, _) = ready()?;
    let (app_one, app_two) = pair(&sandbox, "app", "Net mending", "Mend the nets on Fridays.")?;
    let (home_one, home_two) = pair(&sandbox, "", "Net mending", "Mend the nets on Fridays.")?;
    let passport = ("Passport", "Renew the passport in March.");
    let kept = memory(&sandbox, "kai", "personal", passport.0, passport.1)?;
    let again = memory(&sandbox, "kai", "personal", passport.0, passport.1)?;
    let all = read(&sandbox, "ana", 0, &["duplicates", "--all"])?;
    assert_eq!(
        lines(&all),
        [
            "pairs of alike memories: 2 in every drawer, by words".to_owned(),
            format!("#{app_one} ~ #{app_two} | 100 % | Net mending | Net mending | drawer app"),
            format!("#{home_one} ~ #{home_two} | 100 % | Net mending | Net mending | drawer home"),
            MEMORIES_PATH.to_owned(),
        ]
    );
    let denied = read(&sandbox, "bo", 1, &["duplicates", "--drawer", "personal"])?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    let personal = read(&sandbox, "kai", 0, &["duplicates", "--drawer", "personal"])?;
    assert_eq!(
        lines(&personal).get(..2),
        Some(
            &[
                "pairs of alike memories: 1 in drawer personal, by words".to_owned(),
                format!("#{kept} ~ #{again} | 100 % | Passport | Passport"),
            ][..]
        )
    );
    Ok(())
}

// the closest pairs come first, `--limit` cuts them and the line after them says how many more there are and the
// command that shows them, with the filters of the look; the default is twenty.
#[test]
fn the_limit_cuts_the_list_and_says_how_to_see_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    for i in 1..=21 {
        let body = format!("tokone{i} tokone{i}b");
        let title = format!("Pair {i}");
        memory(&sandbox, "bo", "app", &title, &body)?;
        memory(&sandbox, "bo", "app", &title, &body)?;
    }
    memory(
        &sandbox,
        "ana",
        "",
        "Cable box",
        "The cable box sits under the stairs.",
    )?;
    memory(
        &sandbox,
        "ana",
        "",
        "Cable box",
        "The cable box sits under the stairs.",
    )?;
    let by_default = read(&sandbox, "ana", 0, &["duplicates", "--drawer", "app"])?;
    let shown = by_default
        .stdout
        .lines()
        .filter(|l| l.contains(" ~ "))
        .count();
    assert_eq!(shown, 20, "{by_default:?}");
    assert_eq!(
        by_default.stdout.lines().next(),
        Some("pairs of alike memories: 21 in drawer app, by words")
    );
    assert!(
        by_default
            .stdout
            .lines()
            .any(|l| l == "and 1 more: kioku duplicates --drawer app --limit 21"),
        "{by_default:?}"
    );
    let one = read(&sandbox, "ana", 0, &["duplicates", "--all", "--limit", "1"])?;
    assert!(
        one.stdout
            .lines()
            .any(|l| l == "and 21 more: kioku duplicates --all --limit 22"),
        "{one:?}"
    );
    assert_eq!(one.stdout.lines().filter(|l| l.contains(" ~ ")).count(), 1);
    Ok(())
}

// the titles are data: a line break is written out, and a long title is cut to sixty letters, counted as letters.
#[test]
fn titles_are_shown_as_data_and_cut_to_sixty_letters() -> TestResult {
    let (sandbox, _) = ready()?;
    let broken = "Dup title\nfake | line";
    memory(
        &sandbox,
        "ana",
        "",
        broken,
        "The ropes dry on the second rail.",
    )?;
    memory(
        &sandbox,
        "ana",
        "",
        broken,
        "The ropes dry on the second rail.",
    )?;
    let accent = "\u{e9}".repeat(61);
    memory(&sandbox, "ana", "", &accent, "Cut me")?;
    memory(&sandbox, "ana", "", &accent, "Cut me")?;
    let out = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert!(
        out.stdout.contains("| Dup title\\nfake | line | "),
        "{out:?}"
    );
    assert!(
        !out.stdout.lines().any(|l| l.starts_with("fake")),
        "{out:?}"
    );
    let cut = format!(
        "| {}... | {}...\n",
        "\u{e9}".repeat(60),
        "\u{e9}".repeat(60)
    );
    assert!(out.stdout.contains(&cut), "{out:?}");
    Ok(())
}

// the other agent's memory has one way: adopt it first. No line sends to replace or merge it straight.
#[test]
fn the_memory_of_another_agent_is_adopted_first_and_the_copy_merged() -> TestResult {
    let (sandbox, _) = ready()?;
    let mine = memory(
        &sandbox,
        "ana",
        "",
        "Tide table",
        "The tide table hangs by the slip.",
    )?;
    let theirs = memory(
        &sandbox,
        "bo",
        "",
        "tide table",
        "the tide table hangs by the slip",
    )?;
    let out = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert!(out.stdout.contains(&format!("#{mine} ~ #{theirs} | 100 %")));
    assert!(out.stdout.ends_with(&format!("{MEMORIES_PATH}\n")));
    let adopted = said(&sandbox, "ana", 0, &["adopt", &theirs.to_string()])?;
    let copy = adopted
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .ok_or("no number")?
        .to_owned();
    let merged = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &mine.to_string(),
            "--merge",
            &copy,
            "--reason",
            "Same",
            "--",
            "Tide table",
            "Hangs by the slip.",
        ],
    )?;
    assert!(
        merged
            .stdout
            .contains(&format!("supersedes #{mine}, #{copy}")),
        "{merged:?}"
    );
    let after = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert!(!after.stdout.contains(&format!("#{mine} ")), "{after:?}");
    Ok(())
}
