//! `kioku brief`: the work that is alive. What is active (three lines, the one that moved last first, with its day
//! and who holds it), what is parked with the note it was left with (three), what is open (two), the rest counted
//! with the command that lists it, and what is never shown.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{agents, assert_fits, brief, day, lines, section};
use harness::TestResult;
use tasks::{open, ready, said, take};

/// Opens a task as `agent` and takes it.
fn active(
    sandbox: &harness::Sandbox,
    agent: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let id = open(sandbox, agent, title)?;
    take(sandbox, agent, &id)?;
    Ok(id)
}

/// Opens a task as `agent`, takes it and parks it with a note.
fn parked(
    sandbox: &harness::Sandbox,
    agent: &str,
    title: &str,
    note: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let id = active(sandbox, agent, title)?;
    said(sandbox, agent, 0, &["park", &id, "--note", note])?;
    Ok(id)
}

// three active tasks come, the one that moved last first, each with the day of its last move and who holds it ("you"
// for the reader); the fourth is counted with the command that lists the active ones.
#[test]
fn the_active_work_comes_last_moved_first_with_its_day_and_who_holds_it() -> TestResult {
    let (sandbox, _) = ready()?;
    agents(&sandbox, &["c1", "c2"])?;
    let gate = active(&sandbox, "ana", "Paint the gate")?;
    let roof = active(&sandbox, "bo", "Fix the roof")?;
    let shed = active(&sandbox, "c1", "Wire the shed")?;
    let yard = active(&sandbox, "c2", "Sweep the yard")?;
    said(&sandbox, "ana", 0, &["note", &gate, "Primer is dry"])?;
    let today = day(&sandbox, 0)?;
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&out, "active:"),
        [
            format!("  {gate} | since {today} | Paint the gate | held by you"),
            format!("  {yard} | since {today} | Sweep the yard | held by c2"),
            format!("  {shed} | since {today} | Wire the shed | held by c1"),
            "  and 1 more | kioku list --active".to_owned(),
        ]
    );
    assert!(!out.stdout.contains(&roof), "{out:?}");
    assert!(!out.stdout.contains("nothing alive"), "{out:?}");
    let other = brief(&sandbox, "c2", &[])?;
    assert!(
        section(&other, "active:")
            .contains(&format!("  {yard} | since {today} | Sweep the yard | held by you").as_str()),
        "{other:?}"
    );
    Ok(())
}

// parked tasks come with the note they were left with and no day, the one that moved last first; a later note does not
// take the place of the one it was left with.
#[test]
fn parked_work_keeps_the_note_it_was_left_with() -> TestResult {
    let (sandbox, _) = ready()?;
    let oil = parked(&sandbox, "ana", "Oil the hinges", "Waiting for oil")?;
    let fence = parked(&sandbox, "ana", "Mend the fence", "Waiting for planks")?;
    let hall = parked(&sandbox, "bo", "Tile the hall", "Waiting for tiles")?;
    let door = parked(&sandbox, "bo", "Hang the door", "Waiting for hinges")?;
    said(&sandbox, "bo", 0, &["note", &hall, "Tiles come on Monday"])?;
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&out, "parked, with where it was left:"),
        [
            format!("  {hall} | Tile the hall | left: Waiting for tiles"),
            format!("  {door} | Hang the door | left: Waiting for hinges"),
            format!("  {fence} | Mend the fence | left: Waiting for planks"),
            "  and 1 more | kioku list --parked".to_owned(),
        ]
    );
    assert!(!out.stdout.contains(&oil), "{out:?}");
    assert!(!out.stdout.contains("active:"), "{out:?}");
    Ok(())
}

// open tasks come newest first, two of them, with neither a day nor a note; ideas and the parent that holds them
// are not work and never come.
#[test]
fn open_work_comes_newest_first_and_ideas_are_left_out() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "ana", "Buy a ladder")?;
    let cement = open(&sandbox, "ana", "Order cement bags")?;
    let plumber = open(&sandbox, "bo", "Hire a plumber")?;
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "A wild notion about quiet fans"],
    )?;
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&out, "open:"),
        [
            format!("  {plumber} | Hire a plumber"),
            format!("  {cement} | Order cement bags"),
            "  and 1 more | kioku list --open".to_owned(),
        ]
    );
    assert!(!out.stdout.contains("notion"), "{out:?}");
    assert!(!out.stdout.to_lowercase().contains("idea"), "{out:?}");
    assert!(
        !out.stdout.contains("active:") && !out.stdout.contains("parked"),
        "{out:?}"
    );
    assert_fits(&out, 27);
    Ok(())
}

// the order that lists the rest says the drawer when it was named, and says --all for the whole house; the sections
// come in their order.
#[test]
fn the_rest_is_counted_with_the_command_that_lists_it() -> TestResult {
    let (sandbox, _) = ready()?;
    agents(&sandbox, &["c1", "c2", "c3", "d1"])?;
    for (agent, title) in [
        ("c1", "Paint the gate"),
        ("c2", "Fix the roof"),
        ("c3", "Wire the shed"),
        ("bo", "Sweep the yard"),
    ] {
        active(&sandbox, agent, title)?;
    }
    for (title, note) in [
        ("Oil the hinges", "a"),
        ("Mend the fence", "b"),
        ("Tile the hall", "c"),
        ("Hang the door", "d"),
    ] {
        parked(&sandbox, "d1", title, note)?;
    }
    for title in ["Buy a ladder", "Order cement bags", "Hire a plumber"] {
        open(&sandbox, "ana", title)?;
    }
    let named = brief(&sandbox, "ana", &["--drawer", "home"])?;
    for (header, rest) in [
        (
            "active:",
            "  and 1 more | kioku list --active --drawer home",
        ),
        (
            "parked, with where it was left:",
            "  and 1 more | kioku list --parked --drawer home",
        ),
        ("open:", "  and 1 more | kioku list --open --drawer home"),
    ] {
        assert_eq!(section(&named, header).last(), Some(&rest), "{named:?}");
    }
    let all = brief(&sandbox, "ana", &["--all"])?;
    assert_eq!(
        section(&all, "active:").last(),
        Some(&"  and 1 more | kioku list --active --all")
    );
    assert_eq!(
        section(&all, "open:").last(),
        Some(&"  and 1 more | kioku list --open --all")
    );
    let at = |text: &str| all.stdout.find(text).unwrap_or(usize::MAX);
    assert!(
        at("active:") < at("parked, with") && at("parked, with") < at("open:"),
        "{all:?}"
    );
    assert!(at("open:") < at("kioku search"), "{all:?}");
    assert_fits(&named, 27);
    assert_fits(&all, 27);
    Ok(())
}

// the brief of the whole house puts the drawer in front of each line and leaves the personal drawer out, even for
// an agent that may write in it; the personal drawer opens by its name.
#[test]
fn every_drawer_names_the_drawer_of_each_line_and_leaves_the_personal_one_out() -> TestResult {
    let (sandbox, _) = ready()?;
    let sweep = active(&sandbox, "ana", "Sweep the yard")?;
    let made = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--why",
            "Because it is needed",
            "Wire the shed",
        ],
    )?;
    let wire = tasks::opened_id(&made);
    said(
        &sandbox,
        "kai",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "Because it is needed",
            "Pay the secret tax",
        ],
    )?;
    let today = day(&sandbox, 0)?;
    let all = brief(&sandbox, "kai", &["--all"])?;
    assert_eq!(
        section(&all, "active:"),
        [format!(
            "  [home] {sweep} | since {today} | Sweep the yard | held by ana"
        )]
    );
    assert_eq!(
        section(&all, "open:"),
        [format!("  [app] {wire} | Wire the shed")]
    );
    assert!(!all.stdout.contains("secret tax"), "{all:?}");
    let personal = brief(&sandbox, "kai", &["--drawer", "personal"])?;
    assert!(
        personal.stdout.contains("Pay the secret tax"),
        "{personal:?}"
    );
    assert!(!personal.stdout.contains("Sweep the yard"), "{personal:?}");
    Ok(())
}

// a title or a note that is too long to fit gives way, and the day, who holds the task and the note stay.
#[test]
fn a_long_title_gives_way_before_the_day_the_holder_and_the_note() -> TestResult {
    let (sandbox, _) = ready()?;
    let long_title = format!("w1x w1y w1z \u{1f600} {}", "x".repeat(300));
    let held = active(&sandbox, "bo", &long_title)?;
    let other = format!("w2x w2y w2z {}", "y".repeat(300));
    let left = parked(&sandbox, "ana", &other, &format!("z{}", "z".repeat(300)))?;
    let today = day(&sandbox, 0)?;
    let out = brief(&sandbox, "ana", &[])?;
    let rows = section(&out, "active:");
    let row = rows.first().copied().unwrap_or_default();
    assert!(
        row.starts_with(&format!("  {held} | since {today} | w1x w1y w1z ")),
        "{row}"
    );
    assert!(row.ends_with("... | held by bo"), "{row}");
    let parked_rows = section(&out, "parked, with where it was left:");
    let parked_row = parked_rows.first().copied().unwrap_or_default();
    assert!(
        parked_row.starts_with(&format!("  {left} | ")),
        "{parked_row}"
    );
    assert!(parked_row.contains(" | left: zzz"), "{parked_row}");
    assert_fits(&out, 27);
    Ok(())
}

// what a person wrote in a title or a note never shows a line break or a control character.
#[test]
fn what_people_wrote_is_escaped_in_every_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = active(&sandbox, "bo", "Fix\nthe \u{1b}[31mroof")?;
    let park = parked(&sandbox, "ana", "Mend the fence", "One\nTwo \u{1b}[2J")?;
    let out = brief(&sandbox, "ana", &[])?;
    assert!(
        section(&out, "active:")
            .iter()
            .any(|row| row.contains("| Fix\\nthe \\u{1b}[31mroof |")),
        "{out:?}"
    );
    assert!(
        section(&out, "parked, with where it was left:")
            .iter()
            .any(|row| row.starts_with(&format!("  {park} | "))
                && row.ends_with("| left: One\\nTwo \\u{1b}[2J")),
        "{out:?}"
    );
    assert!(out.stdout.contains(&id), "{out:?}");
    assert_fits(&out, 27);
    assert_eq!(lines(&out).len(), out.stdout.matches('\n').count());
    Ok(())
}
