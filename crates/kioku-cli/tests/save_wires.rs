//! `kioku save` says what its words name and writes no mention for it, only `--thing` writes one; `supersede` says the same
//! for its new memory.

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
        "SELECT ifnull(group_concat(name, ','), '') FROM (SELECT t.name AS name FROM mention AS m JOIN thing AS t \
         ON t.id = m.thing WHERE m.memory = {memory} ORDER BY t.name)"
    ))
}

// saving reads the things its title and body name, by name or by alias, in the drawer of the memory and in home, as whole
// words of four letters or more, and writes no mention for them; only `--thing` writes its own. A short name, a piece of a
// word, a thing of another drawer, a personal thing and a name that two things share are not named, and no thing is made.
#[test]
fn saving_reads_what_its_words_name_and_writes_no_mention_for_it() -> TestResult {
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
    let mentions = map.text("SELECT count(*) FROM mention")?;
    let out = save_with(
        &map,
        &["--drawer", "app"],
        "Notes about the SHED",
        "The pottery\nKILN runs hot. The mixbot, an ox and a wheelbarrow climb the ladder; brush the diary.",
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.stdout.lines().nth(1),
        Some("names: Shed (site), Pottery Kiln (machine), Glaze Mixer (machine)"),
        "{out:?}"
    );
    assert_eq!(map.text("SELECT count(*) FROM mention")?, mentions);
    assert_eq!(map.text("SELECT count(*) FROM thing")?, things);
    let by_hand = save_with(
        &map,
        &["--drawer", "app", "--thing", "Wheel:machine"],
        "Kiln and wheel",
        "The pottery kiln stands by the wheel.",
    )?;
    assert_eq!(by_hand.code, 0, "{by_hand:?}");
    assert_eq!(mentioned(&map, wiring::number_of(&by_hand)?)?, "Wheel");
    Ok(())
}

// the answer says in one line what `--thing` said and what the words name, each thing once, or where it looked when there is
// none; a name that two things share is said in one more line, with the forms that pick one.
#[test]
fn the_answer_says_what_it_names() -> TestResult {
    let map = Map::new()?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "pat")?;
    map.hand_thing("home", "Shed", "", "pat")?;
    map.hand_thing("app", "Brush", "machine", "pat")?;
    map.hand_thing("home", "Brush", "program", "pat")?;
    let out = save_with(
        &map,
        &["--drawer", "app", "--thing", "Wheel:machine"],
        "Kiln notes",
        "The pottery kiln sits in the shed by the wheel; the brush is by the door.",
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
                    "not counted, a name that several things share: Brush (machine in app, program in home); pick one with: kioku wire {memory} --thing \"Brush:<kind>\" or --thing \"{}\"",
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
        Some(format!("names: none of its words is a thing of app or of {home}").as_str()),
        "{none:?}"
    );
    let at_home = save_with(
        &map,
        &["--drawer", &home],
        "Porch notes",
        "Nothing known here either.",
    )?;
    assert_eq!(at_home.code, 0, "{at_home:?}");
    assert_eq!(
        at_home.stdout.lines().nth(1),
        Some(format!("names: none of its words is a thing of {home}").as_str()),
        "{at_home:?}"
    );
    Ok(())
}

// supersede says the same line for its new memory, and writes no mention for it.
#[test]
fn supersede_says_what_its_new_memory_names() -> TestResult {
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
    assert_eq!(mentioned(&map, memory)?, "");
    Ok(())
}
