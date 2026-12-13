//! `kioku save --thing`: the memory is saved as always and then the things it talks about are noted with the rules of `wire`; the
//! answer is the same when all goes well, a thing that is badly written stops the save, and what fails at noting leaves the memory
//! saved with one line that says how to note the things.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::{Out, TestResult};
use wiring::{Map, at};

fn save_with(
    map: &Map,
    agent: &str,
    args: &[&str],
    title: &str,
    body: &str,
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut words = vec!["save"];
    words.extend_from_slice(args);
    words.extend_from_slice(&["--", title, body]);
    map.sandbox.kioku(&words).agent(agent).run()
}

fn memories(map: &Map) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(map.text("SELECT count(*) FROM memory")?.parse()?)
}

// the first line of the answer of `save` is the one it always gave, the `names:` line follows it, and the things are noted
// in the name of who saved.
#[test]
fn the_answer_does_not_change_and_the_things_are_noted() -> TestResult {
    let map = Map::new()?;
    let plain = save_with(
        &map,
        "bo",
        &["--drawer", "app", "--kind", "lesson"],
        "Kiln schedule",
        "A body one",
    )?;
    let with = save_with(
        &map,
        "bo",
        &[
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--thing",
            "Pottery Kiln",
            "--thing",
            "Wheel:machine",
        ],
        "Glaze recipe",
        "Mix the slip on Tuesday",
    )?;
    assert_eq!(with.code, 0, "{with:?}");
    assert_eq!(
        with.stdout.lines().nth(1),
        Some("names: Pottery Kiln (no kind), Wheel (machine)"),
        "{with:?}"
    );
    assert_eq!(with.stdout.lines().count(), 2, "{with:?}");
    assert_eq!(with.stderr, "");
    let shape = |out: &Out| {
        out.stdout
            .lines()
            .next()
            .unwrap_or_default()
            .split(" | ")
            .map(|part| {
                part.chars()
                    .filter(|c| !c.is_ascii_digit())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(shape(&plain), shape(&with));
    let memory = wiring::number_of(&with)?;
    let kiln = map.thing("app", "pottery kiln", "")?;
    let wheel = map.thing("app", "wheel", "machine")?;
    assert_eq!(map.mention(memory, &kiln)?, "bo|0|-");
    assert_eq!(map.mention(memory, &wheel)?, "bo|0|-");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "2");
    Ok(())
}

// without `--thing` nothing is noted, also when the memory replaces another one.
#[test]
fn without_a_thing_nothing_is_noted() -> TestResult {
    let map = Map::new()?;
    let first = map.save("bo", "app", "Kiln schedule")?;
    map.wired("bo", first, &["--thing", "Pottery Kiln:machine"])?;
    let done = map
        .sandbox
        .kioku(&[
            "supersede",
            &first.to_string(),
            "--reason",
            "A fix",
            "--",
            "Kiln again",
            "A new body",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(done.code, 0, "{done:?}");
    save_with(
        &map,
        "bo",
        &["--drawer", "app", "--kind", "lesson"],
        "Shed notes",
        "Another body",
    )?;
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "1");
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "1");
    assert_eq!(map.text("SELECT count(*) FROM thing_alias")?, "0");
    Ok(())
}

// a thing that is badly written is code 2 before the memory is saved; so is `--here`, which `save` does not have.
#[test]
fn a_thing_badly_written_stops_before_saving() -> TestResult {
    let map = Map::new()?;
    let before = map.fingerprint()?;
    for thing in ["Gadget:machin", "Bad\nName", "Kiln:"] {
        let out = save_with(
            &map,
            "bo",
            &["--drawer", "app", "--kind", "lesson", "--thing", thing],
            "Kiln schedule",
            "A body",
        )?;
        assert_eq!(out.code, 2, "{thing:?}: {out:?}");
        assert_eq!(map.fingerprint()?, before, "{thing:?} saved something");
    }
    let here = save_with(
        &map,
        "bo",
        &[
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--here",
            "--thing",
            "Kiln:machine",
        ],
        "Kiln schedule",
        "A body",
    )?;
    assert_eq!(here.code, 2, "{here:?}");
    assert_eq!(map.fingerprint()?, before);
    Ok(())
}

// what is only known when the thing is looked for leaves the memory saved, with one `note:` line that says how to note the
// things; not even the good thing is noted.
#[test]
fn what_fails_at_noting_leaves_the_memory_saved_with_a_note() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("yard", "Slip Tank", "machine", "bo")?;
    map.hand_thing("app", "Slip Tank", "data", "bo")?;
    let count = memories(&map)?;
    let out = save_with(
        &map,
        "bo",
        &[
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--thing",
            "Good Thing:machine",
            "--thing",
            &at("Ghost Unit", "nowhere"),
        ],
        "Kiln schedule",
        "A body",
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(memories(&map)?, count + 1);
    let memory = wiring::number_of(&out)?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{out:?}");
    assert!(lines[0].starts_with("saved #"), "{out:?}");
    assert!(lines[1].starts_with("names: "), "{out:?}");
    assert!(
        lines[2].starts_with(&format!("note: memory #{memory} is saved")),
        "{out:?}"
    );
    assert!(
        lines[2].contains(&format!("kioku wire {memory} --thing")),
        "{out:?}"
    );
    assert_eq!(
        map.text("SELECT state FROM memory ORDER BY id DESC LIMIT 1")?,
        "current"
    );
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "2");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "0");
    let twice = save_with(
        &map,
        "bo",
        &[
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--thing",
            &at("Slip Tank:machine", "yard"),
        ],
        "Shed notes",
        "A body again",
    )?;
    assert_eq!(twice.code, 0, "{twice:?}");
    assert_eq!(twice.stdout.lines().count(), 2, "{twice:?}");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "1");
    Ok(())
}

// a name that several things answer to is a note, and the note does not name what the caller does not see.
#[test]
fn a_name_with_several_things_is_a_note_that_names_only_what_is_seen() -> TestResult {
    let map = Map::new()?;
    map.add_drawer("shop", "projects/shop")?;
    map.hand_thing("yard", "Tongs", "machine", "bo")?;
    map.hand_thing("shop", "Tongs", "machine", "bo")?;
    let out = save_with(
        &map,
        "bo",
        &["--drawer", "app", "--kind", "lesson", "--thing", "Tongs"],
        "Kiln schedule",
        "A body",
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("note: memory #"), "{out:?}");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "0");
    let tied = save_with(
        &map,
        "tia",
        &["--drawer", "app", "--kind", "lesson", "--thing", "Tongs"],
        "Other notes",
        "A body again",
    )?;
    assert_eq!(tied.code, 0, "{tied:?}");
    assert_eq!(tied.stdout.lines().count(), 2, "{tied:?}");
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE drawer = 'app'")?,
        "1"
    );
    Ok(())
}

// with `--task` the things are of the drawer of the task, and when the door stops the save with code 4 no thing is noted.
#[test]
fn a_task_gives_its_drawer_to_the_things_and_the_door_notes_nothing() -> TestResult {
    let map = Map::new()?;
    let opened = map
        .sandbox
        .kioku(&[
            "open",
            "--why",
            "Because it is needed",
            "--",
            "Send the invoices",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let task = opened
        .stdout
        .strip_prefix("opened ")
        .and_then(|rest| rest.split(' ').next())
        .ok_or("no task id")?
        .to_owned();
    let first = save_with(
        &map,
        "bo",
        &[
            "--task",
            &task,
            "--kind",
            "lesson",
            "--thing",
            "Ledger:data",
        ],
        "Corrected invoices go out",
        "Corrected invoices go out every month",
    )?;
    assert_eq!(first.code, 0, "{first:?}");
    let drawer = map.text("SELECT drawer FROM memory ORDER BY id DESC LIMIT 1")?;
    assert_eq!(
        map.text("SELECT drawer FROM thing WHERE plain = 'ledger'")?,
        drawer
    );
    let before = map.fingerprint()?;
    let stopped = save_with(
        &map,
        "bo",
        &[
            "--task",
            &task,
            "--kind",
            "lesson",
            "--thing",
            "Printer:machine",
        ],
        "Corrected invoice goes out",
        "The corrected invoice goes out every month",
    )?;
    assert_eq!(stopped.code, 4, "{stopped:?}");
    assert_eq!(map.fingerprint()?, before);
    Ok(())
}

// a personal memory makes its things in the personal drawer.
#[test]
fn a_personal_memory_makes_its_things_in_the_personal_drawer() -> TestResult {
    let map = Map::new()?;
    let out = save_with(
        &map,
        "ana",
        &[
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "--thing",
            "Secret Plan:data",
        ],
        "Diary",
        "A private body",
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(out.stdout.lines().count(), 2, "{out:?}");
    assert_eq!(
        map.text("SELECT drawer FROM thing WHERE plain = 'secret plan'")?,
        "personal"
    );
    Ok(())
}

// a kind for a thing without one that a merged thing keeps is a note, and the memory stays saved.
#[test]
fn a_merged_name_is_a_note_when_a_kind_would_be_given() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("app", "Old Kiln", "machine", "bo")?;
    map.hand_thing("app", "New Kiln", "machine", "bo")?;
    let old = map.thing("app", "old kiln", "machine")?;
    let new = map.thing("app", "new kiln", "machine")?;
    map.hand(&format!(
        "UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = {new} WHERE id = {old}"
    ))?;
    map.hand_thing("app", "Old Kiln", "", "bo")?;
    let out = save_with(
        &map,
        "bo",
        &[
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--thing",
            "Old Kiln:machine",
        ],
        "Kiln schedule",
        "A body",
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains("note: memory #") && out.stdout.contains("was merged"),
        "{out:?}"
    );
    assert!(!out.all().contains("constraint"), "{out:?}");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "0");
    Ok(())
}
