//! `kioku show <task>`: the live children, the current memories with a body that is cut or, from eleven, an index
//! with no body, how many do not count and where to read them, and the unverified jots after the memories.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, TestResult, numbers};
use tasks::{open, open_child, ready, said, take};

fn save(
    sandbox: &harness::Sandbox,
    agent: &str,
    task: &str,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        agent,
        0,
        &[
            "save", "--task", task, "--kind", "lesson", "--new", "--", title, body,
        ],
    )?;
    let number = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default();
    Ok(number.parse()?)
}

fn line_of(out: &Out, start: &str) -> Option<usize> {
    out.stdout.lines().position(|line| line.starts_with(start))
}

// a task says its live children one to a line, with the debt marked, and not the closed ones; it says nothing about
// memories or jots when it has none.
#[test]
fn a_task_names_its_live_children_and_nothing_else_when_it_has_no_memories() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let primer = open_child(&sandbox, "ana", &fence, "Buy primer")?;
    let rails = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &fence,
            "--debt",
            "--why",
            "Left owing",
            "Sand the rails",
        ],
    )?;
    let rails = tasks::opened_id(&rails);
    let sprayer = open_child(&sandbox, "ana", &fence, "Rent a sprayer")?;
    take(&sandbox, "ana", &sprayer)?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &sprayer, "--abandoned", "--reason", "Not needed"],
    )?;
    let out = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert!(
        out.stdout
            .lines()
            .any(|line| line == format!("child {primer} | open | Buy primer")),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line == format!("child {rails} | open | Sand the rails | debt")),
        "{out:?}"
    );
    assert!(!out.stdout.contains(&sprayer), "{out:?}");
    assert!(numbers(&out).is_empty(), "{out:?}");
    for absent in ["not memories", "not current", "none current", "more"] {
        assert!(!out.stdout.contains(absent), "{absent}: {out:?}");
    }
    Ok(())
}

// up to ten current memories come with their header and the start of their body, the newest first, and only the
// ones of the task; a long body is cut and says how to read it all.
#[test]
fn up_to_ten_memories_come_with_a_cut_body() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    let first = save(
        &sandbox,
        "ana",
        &fence,
        "Primer coat",
        "Two coats of primer first",
    )?;
    let long = "long body word ".repeat(200);
    let second = save(&sandbox, "ana", &fence, "Colour", &long)?;
    said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "Loose one", "Loose body alpha"],
    )?;
    save(&sandbox, "ana", &roof, "Tiles", "Other task body")?;
    let out = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert_eq!(numbers(&out), [second, first], "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|line| line == "> Two coats of primer first"),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(&format!("kioku show {second}")),
        "{out:?}"
    );
    assert!(out.stdout.len() < 2_200, "{}", out.stdout.len());
    assert!(!out.stdout.contains("Other task body"), "{out:?}");
    Ok(())
}

// a replaced memory is not shown with its text: a line says how many do not count and where to see them; with --all
// they come apart after the current ones and each says what replaced it; --all with a memory number is a usage error.
#[test]
fn what_does_not_count_is_counted_and_comes_apart_with_all() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let first = save(
        &sandbox,
        "ana",
        &fence,
        "Primer coat",
        "Two coats of primer first",
    )?;
    let second = save(&sandbox, "ana", &fence, "Colour", "The fence goes green")?;
    let newer = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &first.to_string(),
            "--reason",
            "Three",
            "--",
            "Primer coat",
            "Three coats of primer",
        ],
    )?;
    let newer: i64 = newer
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .parse()?;
    let out = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert_eq!(numbers(&out), [newer, second], "{out:?}");
    assert!(!out.stdout.contains("Two coats of primer first"), "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|line| line == format!("1 not current; see them with: kioku show {fence} --all")),
        "{out:?}"
    );
    let all = said(&sandbox, "bo", 0, &["show", &fence, "--all"])?;
    assert_eq!(numbers(&all), [newer, second, first], "{all:?}");
    assert!(
        all.stdout.contains(&format!("superseded by #{newer}")),
        "{all:?}"
    );
    assert!(!all.stdout.contains("Two coats of primer first"), "{all:?}");
    assert!(
        line_of(&all, "not current") > line_of(&all, &format!("#{second} |")),
        "{all:?}"
    );
    for bad in [first.to_string(), format!("#{first}")] {
        let refused = said(&sandbox, "bo", 2, &["show", &bad, "--all"])?;
        assert!(refused.stderr.contains("--all"), "{refused:?}");
        assert!(refused.stderr.contains("task"), "{refused:?}");
    }
    Ok(())
}

// a task whose memories are all replaced says that none is current, how many do not count and where to see them;
// with --all it says no such thing and shows them.
#[test]
fn a_task_with_nothing_current_says_so() -> TestResult {
    let (sandbox, _) = ready()?;
    let plugs = open(&sandbox, "ana", "Tune the engine")?;
    let attic = open(&sandbox, "ana", "Sweep the attic")?;
    let worn = save(&sandbox, "ana", &plugs, "Plugs", "The plugs are worn")?;
    let dust = save(&sandbox, "ana", &attic, "Dust", "The attic is dusty")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &dust.to_string(),
            "--merge",
            &worn.to_string(),
            "--reason",
            "One note",
            "--",
            "Plugs and dust",
            "Worn plugs and a dusty attic",
        ],
    )?;
    let out = said(&sandbox, "ana", 0, &["show", &plugs])?;
    assert!(out.stdout.contains("none current"), "{out:?}");
    assert!(out.stdout.contains("1 not current"), "{out:?}");
    assert!(
        out.stdout.contains(&format!("kioku show {plugs} --all")),
        "{out:?}"
    );
    let all = said(&sandbox, "ana", 0, &["show", &plugs, "--all"])?;
    assert!(all.stdout.contains("not current"), "{all:?}");
    assert!(!all.stdout.contains("none current"), "{all:?}");
    assert_eq!(numbers(&all), [worn], "{all:?}");
    Ok(())
}

// from eleven current memories the body goes and an index comes: the memories with no origin first, the newest first,
// and then the ones that came from another store by the number of their origin, the highest first; at most twenty
// and how many more; a title of seventy letters comes whole and a longer one is cut to seventy with dots.
#[test]
fn from_eleven_memories_an_index_with_a_fixed_order_and_cut_titles() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let mut natives = Vec::new();
    for n in 1..=9 {
        natives.insert(
            0,
            save(
                &sandbox,
                "ana",
                &fence,
                &format!("Native note {n}"),
                &format!("native body {n}"),
            )?,
        );
    }
    let mut origins = Vec::new();
    for (title, origin) in [("From five", "5"), ("From nine", "9"), ("From seven", "7")] {
        let out = said(
            &sandbox,
            "ana",
            0,
            &[
                "save",
                "--task",
                &fence,
                "--kind",
                "lesson",
                "--new",
                "--origin",
                &format!("engram:{origin}"),
                "--",
                title,
                "old body",
            ],
        )?;
        let number: i64 = out
            .stdout
            .strip_prefix("saved #")
            .and_then(|rest| rest.split(' ').next())
            .unwrap_or_default()
            .parse()?;
        origins.push((origin.parse::<i64>()?, number));
    }
    origins.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
    let seventy = "T".repeat(70);
    let ninety = "U".repeat(90);
    let l7 = save(&sandbox, "ana", &fence, &seventy, "body of the seventy")?;
    let l9 = save(&sandbox, "ana", &fence, &ninety, "body of the ninety")?;
    let out = said(&sandbox, "bo", 0, &["show", &fence])?;
    let mut expected = vec![l9, l7];
    expected.extend(natives.iter().copied());
    expected.extend(origins.iter().map(|(_, number)| *number));
    assert_eq!(numbers(&out), expected, "{out:?}");
    assert!(
        !out.stdout.lines().any(|line| line.starts_with("> ")),
        "{out:?}"
    );
    assert!(!out.stdout.contains("native body"), "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|line| line.ends_with(&format!("| {seventy}"))),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line.ends_with(&format!("| {}...", "U".repeat(70)))),
        "{out:?}"
    );
    assert!(!out.stdout.contains(&"U".repeat(71)), "{out:?}");
    assert!(!out.stdout.contains(" more"), "{out:?}");
    for n in 10..=18 {
        save(
            &sandbox,
            "ana",
            &fence,
            &format!("Native note {n}"),
            &format!("native body {n}"),
        )?;
    }
    let many = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert_eq!(numbers(&many).len(), 20, "{many:?}");
    assert!(many.stdout.contains("3 more"), "{many:?}");
    assert!(
        many.stdout
            .contains(&format!("kioku search --task {fence}")),
        "{many:?}"
    );
    Ok(())
}

// replacing a memory that came from another store leaves the new one in front, as a memory with no origin; --all
// does not lift the limit of twenty and keeps the index without bodies; with exactly ten the bodies stay.
#[test]
fn the_index_keeps_its_limit_with_all_and_ten_still_have_bodies() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "--origin",
            "engram:9",
            "--",
            "From nine",
            "old body",
        ],
    )?;
    let old: i64 = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .parse()?;
    for n in 1..=21 {
        save(
            &sandbox,
            "ana",
            &fence,
            &format!("Note {n}"),
            &format!("body {n}"),
        )?;
    }
    let newer = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &old.to_string(),
            "--reason",
            "Rewritten",
            "--",
            "From nine, fixed",
            "new body",
        ],
    )?;
    let newer: i64 = newer
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .parse()?;
    let shown = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert_eq!(numbers(&shown).first(), Some(&newer), "{shown:?}");
    assert!(shown.stdout.contains("1 not current"), "{shown:?}");
    let all = said(&sandbox, "bo", 0, &["show", &fence, "--all"])?;
    assert!(
        all.stdout.contains(&format!("superseded by #{newer}")),
        "{all:?}"
    );
    assert!(all.stdout.contains(" more"), "{all:?}");
    assert!(
        !all.stdout.lines().any(|line| line.starts_with("> ")),
        "{all:?}"
    );
    assert_eq!(numbers(&all).len(), 21, "{all:?}");
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    for n in 1..=10 {
        save(
            &sandbox,
            "ana",
            &roof,
            &format!("Roof note {n}"),
            &format!("roof body {n}"),
        )?;
    }
    let ten = said(&sandbox, "bo", 0, &["show", &roof])?;
    assert_eq!(numbers(&ten).len(), 10, "{ten:?}");
    assert!(
        ten.stdout.lines().any(|line| line == "> roof body 10"),
        "{ten:?}"
    );
    save(&sandbox, "ana", &roof, "Roof note 11", "roof body 11")?;
    let eleven = said(&sandbox, "bo", 0, &["show", &roof])?;
    assert!(
        !eleven.stdout.lines().any(|line| line.starts_with("> ")),
        "{eleven:?}"
    );
    Ok(())
}

// a title is cut by whole characters, and a character that is written as an escape is never left half written;
// a backslash in a title is not taken for the start of an escape.
#[test]
fn a_cut_title_never_splits_a_character_or_an_escape() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let escaped = format!("{}\u{1b}[31mtail end of the title", "a".repeat(69));
    let accents = "\u{e9}".repeat(90);
    let slashes = "\\".repeat(80);
    save(&sandbox, "ana", &fence, &escaped, "body")?;
    save(&sandbox, "ana", &fence, &accents, "body")?;
    save(&sandbox, "ana", &fence, &slashes, "body")?;
    for n in 1..=9 {
        save(&sandbox, "ana", &fence, &format!("Note {n}"), "body")?;
    }
    let out = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert!(
        out.stdout
            .lines()
            .any(|line| line.ends_with(&format!("| {}\\u{{1b}}...", "a".repeat(69)))),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line.ends_with(&format!("| {}...", "\u{e9}".repeat(70)))),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line.ends_with(&format!("| {}...", "\\\\".repeat(70)))),
        "{out:?}"
    );
    assert!(!out.stdout.contains('\u{1b}'), "{out:?}");
    Ok(())
}

// the unverified jots of the task come after the memories, under the heading of search, each with its line and its
// quoted text, only the ones of the task, the reader's own as yours; at most ten, the newest, and how many more.
#[test]
fn the_jots_of_a_task_come_after_its_memories() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    let primer = save(
        &sandbox,
        "ana",
        &fence,
        "Primer coat",
        "Two coats of primer first",
    )?;
    let before = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert!(!before.stdout.contains("jot #"), "{before:?}");
    said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &fence, "The primer is in the shed"],
    )?;
    said(
        &sandbox,
        "bo",
        0,
        &["jot", "--task", &roof, "Other task jot"],
    )?;
    let out = said(&sandbox, "ana", 0, &["show", &fence])?;
    assert!(out.stdout.contains("not memories"), "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|line| line.starts_with("jot #1 | wil | ")
                && line.ends_with(&format!("| drawer home | task {fence}"))),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line == "> The primer is in the shed"),
        "{out:?}"
    );
    assert!(!out.stdout.contains("Other task jot"), "{out:?}");
    assert!(
        line_of(&out, "jot #1") > line_of(&out, &format!("#{primer} |")),
        "{out:?}"
    );
    let own = said(&sandbox, "wil", 0, &["show", &fence])?;
    assert!(
        own.stdout
            .lines()
            .any(|line| line.starts_with("jot #1 | yours | ")),
        "{own:?}"
    );
    for n in 1..=11 {
        said(
            &sandbox,
            "wil",
            0,
            &["jot", "--task", &fence, &format!("Extra jot number {n}")],
        )?;
    }
    let many = said(&sandbox, "ana", 0, &["show", &fence])?;
    assert_eq!(
        many.stdout
            .lines()
            .filter(|line| line.starts_with("jot #"))
            .count(),
        10,
        "{many:?}"
    );
    assert!(many.stdout.contains("2 more"), "{many:?}");
    assert!(
        many.stdout
            .contains(&format!("kioku search --task {fence}")),
        "{many:?}"
    );
    assert!(many.stdout.contains("Extra jot number 11"), "{many:?}");
    assert!(!many.stdout.contains("Extra jot number 1\n"), "{many:?}");
    Ok(())
}

// the agent that is tied to other drawers does not see the task, its memories or its title.
#[test]
fn a_tied_agent_does_not_see_the_task_of_another_drawer() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    save(&sandbox, "ana", &fence, "Colour", "The fence goes green")?;
    let tied = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    let out = said(&sandbox, "tia", 1, &["show", &fence])?;
    assert!(
        !out.all().contains("Colour") && !out.all().contains("Paint the fence"),
        "{out:?}"
    );
    Ok(())
}

// ten live children are named and the rest are counted.
#[test]
fn only_ten_live_children_are_named_and_the_rest_are_counted() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let steps = [
        "Scrape the old paint",
        "Wash the boards",
        "Fill the cracks",
        "Sand the corners",
        "Cover the flowers",
        "Mix the colour",
        "Cut the edges",
        "Roll the sides",
        "Check the gate",
        "Clean the brushes",
        "Return the ladder",
        "Throw the cans",
    ];
    for step in steps {
        open_child(&sandbox, "ana", &fence, step)?;
    }
    let out = said(&sandbox, "bo", 0, &["show", &fence])?;
    assert_eq!(
        out.stdout
            .lines()
            .filter(|line| line.starts_with("child "))
            .count(),
        10,
        "{out:?}"
    );
    assert!(out.stdout.contains("2 more live children"), "{out:?}");
    Ok(())
}
