//! `kioku save` wires a memory to the things of the map that its words name, says what it wired, `supersede` does the same,
//! and `kioku admin wire-text` applies the same wiring to the memories already saved.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::{Out, TestResult};
use wiring::{Map, at};

fn save_with(
    map: &Map,
    args: &[&str],
    title: &str,
    body: &str,
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut words = vec!["save", "--kind", "lesson"];
    words.extend_from_slice(args);
    words.extend_from_slice(&["--", title, body]);
    map.sandbox.kioku(&words).agent("bo").run()
}

/// The names of the things that a memory mentions, sorted, as one text.
fn mentioned(map: &Map, memory: i64) -> Result<String, Box<dyn std::error::Error>> {
    map.text(&format!(
        "SELECT group_concat(name, ',') FROM (SELECT t.name AS name FROM mention AS m JOIN thing AS t ON t.id = m.thing \
         WHERE m.memory = {memory} ORDER BY t.name)"
    ))
}

// saving wires the memory to the things its title and body name, by name or by alias, in the drawer of the memory and in
// home, as whole words of four letters or more and as `--thing` would; a short name, a piece of a word, a thing of another
// drawer, a personal thing and a name that two things share are not wired, and no thing is made.
#[test]
fn saving_wires_the_things_its_words_name() -> TestResult {
    let map = Map::new()?;
    for (drawer, name, kind) in [
        ("app", "Pottery Kiln", "machine"),
        ("app", "Glaze Mixer", "machine"),
        ("home", "Shed", "site"),
        ("app", "Ox", "machine"),
        ("app", "Wheel", "machine"),
        ("yard", "Ladder", "machine"),
        ("personal", "Diary", "data"),
        ("app", "Brush", "machine"),
        ("home", "Brush", "machine"),
    ] {
        map.hand_thing(drawer, name, kind, "pat")?;
    }
    let setup = map.save("bo", "app", "Setup")?;
    map.wired("bo", setup, &["--alias", "Mixbot = Glaze Mixer:machine"])?;
    let things = map.text("SELECT count(*) FROM thing")?;
    let out = save_with(
        &map,
        &["--drawer", "app"],
        "Notes about the SHED",
        "The pottery\nKILN runs hot. The mixbot, an ox and a wheelbarrow climb the ladder; brush the diary.",
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    let memory = wiring::number_of(&out)?;
    assert_eq!(mentioned(&map, memory)?, "Glaze Mixer,Pottery Kiln,Shed");
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM mention WHERE memory = {memory} AND agent = 'bo' AND by_cable = 0 AND retired_at IS NULL"
        ))?,
        "3"
    );
    assert_eq!(map.text("SELECT count(*) FROM thing")?, things);
    Ok(())
}

// the answer says in one line what the memory was wired to, by `--thing` first and then by its words, or that none of its
// words is a thing; a name that two things share is said in one more line, with the forms that pick one.
#[test]
fn the_answer_says_what_was_wired() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("app", "Pottery Kiln", "machine", "pat")?;
    map.hand_thing("home", "Shed", "", "pat")?;
    map.hand_thing("app", "Brush", "machine", "pat")?;
    map.hand_thing("home", "Brush", "program", "pat")?;
    let out = save_with(
        &map,
        &["--drawer", "app", "--thing", "Wheel:machine"],
        "Kiln notes",
        "The pottery kiln sits in the shed; the brush is by the door.",
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    let memory = wiring::number_of(&out)?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines.get(1..),
        Some(
            &[
                "names: Wheel (machine), Pottery Kiln (machine), Shed (no kind)",
                &format!(
                    "not wired, a name that several things share: Brush (machine in app, program in home); pick one with: kioku wire {memory} --thing \"Brush:<kind>\" or --thing \"{}\"",
                    at("Brush", "<drawer>")
                ),
            ][..]
        ),
        "{out:?}"
    );
    let none = save_with(
        &map,
        &["--drawer", "app"],
        "Garden notes",
        "Nothing here is known.",
    )?;
    assert_eq!(none.code, 0, "{none:?}");
    assert_eq!(
        none.stdout.lines().nth(1),
        Some("names: none of its words is a thing of the map"),
        "{none:?}"
    );
    Ok(())
}

// supersede wires its new memory the same way, and says it.
#[test]
fn supersede_wires_its_new_memory() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("app", "Pottery Kiln", "machine", "pat")?;
    let first = map.save("bo", "app", "Kiln schedule")?;
    let out = map
        .sandbox
        .kioku(&[
            "supersede",
            &first.to_string(),
            "--reason",
            "A fix",
            "--",
            "Kiln schedule",
            "The pottery kiln fires on Monday.",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    let memory = wiring::number_of(&out)?;
    assert_eq!(
        out.stdout.lines().nth(1),
        Some("names: Pottery Kiln (machine)"),
        "{out:?}"
    );
    assert_eq!(mentioned(&map, memory)?, "Pottery Kiln");
    Ok(())
}

// `admin wire-text` applies the wiring to the memories already saved: without `--yes` it only counts what it would wire, by
// thing; with `--yes` it writes it, once; `--drawer` and `--since` choose the memories; only the owner runs it.
#[test]
fn admin_wire_text_wires_what_was_saved() -> TestResult {
    let map = Map::new()?;
    save_with(
        &map,
        &["--drawer", "app"],
        "Kiln day",
        "The pottery kiln is hot.",
    )?;
    save_with(
        &map,
        &["--drawer", "app"],
        "Shed day",
        "The shed and the pottery kiln.",
    )?;
    save_with(
        &map,
        &["--drawer", "yard"],
        "Yard work",
        "Shed of the yard.",
    )?;
    map.hand_thing("app", "Pottery Kiln", "machine", "pat")?;
    map.hand_thing("home", "Shed", "", "pat")?;
    let owner = |args: &[&str]| {
        let mut words = vec!["admin", "wire-text"];
        words.extend_from_slice(args);
        map.sandbox.kioku(&words).run()
    };
    let dry = owner(&["--drawer", "app"])?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert_eq!(
        dry.stdout,
        "admin wire-text | drawer app | 2 memories looked at\nwould wire 2 memories with 3 mentions:\n  Pottery Kiln (machine, drawer app): 2\n  Shed (no kind, drawer home): 1\nnothing is written without --yes\n"
    );
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "0");
    let done = owner(&["--drawer", "app", "--yes"])?;
    assert_eq!(done.code, 0, "{done:?}");
    assert!(
        done.stdout
            .contains("\nwired 2 memories with 3 mentions:\n"),
        "{done:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM mention WHERE agent = 'pat'")?,
        "3"
    );
    let again = owner(&["--all", "--yes"])?;
    assert_eq!(
        again.stdout,
        "admin wire-text | every drawer | 3 memories looked at\nwired 1 memory with 1 mention:\n  Shed (no kind, drawer home): 1\n"
    );
    let later = owner(&["--all", "--since", "2999-01-01"])?;
    assert_eq!(
        later.stdout,
        "admin wire-text | every drawer | since 2999-01-01 | 0 memories looked at\nwould wire no memory\nnothing is written without --yes\n"
    );
    let agent = map
        .sandbox
        .kioku(&["admin", "wire-text", "--all"])
        .agent("bo")
        .run()?;
    assert_ne!(agent.code, 0, "{agent:?}");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "4");
    Ok(())
}
