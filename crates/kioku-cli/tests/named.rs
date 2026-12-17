//! What a memory names by its text, read where a memory is read: the line `names:` of `search`, the block
//! `connected by the map:` and the memories of `kioku thing`. A memory names a thing by a mention, which is stored, or
//! by its text, which is worked out when it is read: a live thing of the drawer of the memory or of `home`, by a name or
//! an alias of four letters or more, as whole words, that no other live thing of those two drawers shares. Reading
//! writes nothing.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::{Out, TestResult, numbers};
use seeing::{Res, Seeing, memory_numbers};

/// Saves a memory as `agent` in `drawer` and gives its number and the whole answer.
fn save(house: &Seeing, agent: &str, drawer: &str, title: &str, body: &str) -> Res<(i64, Out)> {
    let out = house
        .sandbox
        .kioku(&[
            "save", "--drawer", drawer, "--kind", "lesson", "--", title, body,
        ])
        .agent(agent)
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    let first = out.stdout.lines().next().ok_or("no first line")?;
    let rest = first.strip_prefix("saved #").ok_or("not a saved line")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Ok((digits.parse()?, out))
}

/// Saves a memory and gives its number.
fn note(house: &Seeing, agent: &str, drawer: &str, title: &str, body: &str) -> Res<i64> {
    Ok(save(house, agent, drawer, title, body)?.0)
}

/// Runs `kioku search <args>` as `agent` from `folder` and checks that it ends with status 0.
fn search(house: &Seeing, agent: &str, folder: &str, args: &[&str]) -> Res<Out> {
    let mut words = vec!["search"];
    words.extend_from_slice(args);
    let out = house
        .sandbox
        .kioku(&words)
        .agent(agent)
        .dir(&house.folder(folder))
        .run()?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(out)
}

/// The `names:` lines under the memory `number` of an answer of `search`.
fn names_under(out: &Out, number: i64) -> Vec<String> {
    out.stdout
        .lines()
        .skip_while(|line| !line.starts_with(&format!("#{number} ")))
        .skip(1)
        .take_while(|line| !line.starts_with('#'))
        .filter(|line| line.starts_with("  names: "))
        .map(str::to_owned)
        .collect()
}

/// The lines of the block `connected by the map:`.
fn connected(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .skip_while(|line| *line != "connected by the map:")
        .skip(1)
        .take_while(|line| line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// The numbers of the block `connected by the map:`, in the order they come.
fn connected_numbers(out: &Out) -> Vec<i64> {
    numbers(&Out {
        code: 0,
        stdout: connected(out).join("\n"),
        stderr: String::new(),
    })
}

/// The header line of the memories of an answer of `kioku thing`.
fn memories_head(out: &Out) -> String {
    out.stdout
        .lines()
        .find(|line| line.starts_with("memories"))
        .unwrap_or_default()
        .to_owned()
}

/// The text of a memory that names, among other words, a thing of home by its alias (Big Oven, for Kiln), a thing of
/// its own drawer (Glaze Mixer), a thing of another drawer (Dock Crane), a name that two things share (Tool Shed), a
/// name of three letters (Vat) and one of four (Pump).
const FIRING: &str = "The big oven and the glaze mixer ran; the dock crane waited by the tool shed; the vat and \
                      the pump were idle.";

struct World {
    house: Seeing,
    kiln: String,
    text: i64,
    saved: Out,
    oven: i64,
    far: i64,
    both: i64,
    log: i64,
}

/// Kiln (a machine of home, alias Big Oven), Pump and Vat (machines of home), Glaze Mixer (a program of app), Dock
/// Crane (a machine of yard, alias Harbour Lift) and Tool Shed in app and in home. The memory `text` (app) says FIRING
/// and has a mention of Kiln too, given after its save (`saved` is the answer of that save); `oven` (home) and `far` (yard) name Kiln only by the alias in their text; `both`
/// (app) says kiln and the alias; `log` (home) only has a mention of Kiln.
fn world() -> Res<World> {
    let house = Seeing::new()?;
    let home = house.home.clone();
    let kiln = house.thing(&home, "Kiln", "kiln", "machine", "bo")?;
    house.alias(&kiln, "Big Oven", "big oven", None)?;
    house.thing(&home, "Pump", "pump", "machine", "bo")?;
    house.thing(&home, "Vat", "vat", "machine", "bo")?;
    house.thing("app", "Glaze Mixer", "glaze mixer", "program", "bo")?;
    let crane = house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    house.alias(&crane, "Harbour Lift", "harbour lift", None)?;
    house.thing("app", "Tool Shed", "tool shed", "site", "bo")?;
    house.thing(&home, "Tool Shed", "tool shed", "site", "bo")?;
    let (text, saved) = save(&house, "bo", "app", "Firing day", FIRING)?;
    house.mention(text, &kiln)?;
    let oven = note(
        &house,
        "bo",
        &home,
        "Cone six",
        "The big oven reached cone six at noon.",
    )?;
    let far = note(
        &house,
        "bo",
        "yard",
        "Yard firing",
        "Loaded the big oven from the cart.",
    )?;
    let both = note(
        &house,
        "bo",
        "app",
        "Kiln shelves",
        "The kiln and the big oven are one machine.",
    )?;
    let log = note(&house, "bo", &home, "Readings", "Numbers of the week.")?;
    house.mention(log, &kiln)?;
    Ok(World {
        house,
        kiln,
        text,
        saved,
        oven,
        far,
        both,
        log,
    })
}

// A1: one rule decides what a text names, and save, search and thing say the same of one memory: the thing of home by
// its alias, the thing of the drawer of the memory, and the four letters; not the thing of another drawer, not the name
// that two things share, not the name of three letters.
#[test]
fn save_search_and_thing_say_the_same_of_what_a_text_names() -> TestResult {
    let w = world()?;
    let fresh = w.text;
    assert!(
        w.saved
            .stdout
            .lines()
            .any(|line| line == "names: Kiln (machine), Glaze Mixer (program), Pump (machine)"),
        "{:?}",
        w.saved
    );
    let found = search(&w.house, "bo", "app", &["firing"])?;
    assert_eq!(
        names_under(&found, fresh),
        ["  names: Glaze Mixer (program), Kiln (machine), Pump (machine)"],
        "{found:?}"
    );
    for named in ["Kiln", "Pump", "Glaze Mixer"] {
        let out = w.house.shows("bo", "app", &[named])?;
        assert!(memory_numbers(&out).contains(&fresh), "{named}: {out:?}");
    }
    for (name, drawer) in [("Dock Crane", "yard"), ("Tool Shed", "app"), ("Vat", "app")] {
        let out = w.house.shows("bo", "app", &[name, "--drawer", drawer])?;
        assert!(!memory_numbers(&out).contains(&fresh), "{name}: {out:?}");
    }
    Ok(())
}

// A2: under each whole memory, `names:` lists what it names by a mention and by its text, each thing once, in the
// order of the plain names, eight at most and then how many more.
#[test]
fn the_names_line_of_search_reads_the_mentions_and_the_text() -> TestResult {
    let w = world()?;
    let found = search(&w.house, "bo", "app", &["firing"])?;
    assert_eq!(
        names_under(&found, w.text),
        ["  names: Glaze Mixer (program), Kiln (machine), Pump (machine)"],
        "{found:?}"
    );
    assert_eq!(
        names_under(&found, w.far),
        ["  names: Kiln (machine)"],
        "{found:?}"
    );
    for n in 1..=9 {
        let name = format!("Part {n:02}");
        w.house
            .thing("app", &name, &name.to_lowercase(), "program", "bo")?;
    }
    let parts = note(
        &w.house,
        "bo",
        "app",
        "Parts checked",
        "Part 01, Part 02, Part 03, Part 04, Part 05, Part 06, Part 07, Part 08 and Part 09 are fine.",
    )?;
    let crane = w
        .house
        .cell("SELECT id FROM thing WHERE plain = 'dock crane'")?;
    w.house.mention(parts, &crane)?;
    let checked = search(&w.house, "bo", "app", &["checked"])?;
    assert_eq!(
        names_under(&checked, parts),
        [
            "  names: Dock Crane (machine), Part 01 (program), Part 02 (program), Part 03 (program), Part 04 (program), \
             Part 05 (program), Part 06 (program), Part 07 (program), and 2 more"
        ],
        "{checked:?}"
    );
    Ok(())
}

// A3: `connected by the map:` brings the current memories that did not match the words and name a thing of the query by
// a mention or by their text, each once, the newest first, five at most; not one that matched the words, and nothing
// the caller does not see.
#[test]
fn the_map_brings_the_memories_whose_text_names_the_thing() -> TestResult {
    let w = world()?;
    note(
        &w.house,
        "ana",
        "personal",
        "Private oven",
        "The big oven at night.",
    )?;
    let out = search(&w.house, "bo", "app", &["kiln"])?;
    assert_eq!(
        connected_numbers(&out),
        [w.log, w.far, w.oven, w.text],
        "{out:?}"
    );
    assert!(
        connected(&out)
            .iter()
            .all(|line| line.ends_with("| names Kiln")),
        "{out:?}"
    );
    assert!(numbers(&out).contains(&w.both), "{out:?}");
    let mut more = Vec::new();
    for (title, body) in [
        ("Glaze run", "Blue glaze went in the big oven."),
        ("Shelf plan", "Two shelves for the big oven by the window."),
        (
            "Clay order",
            "Forty bags, enough for the big oven until spring.",
        ),
    ] {
        more.push(note(&w.house, "bo", &w.house.home, title, body)?);
    }
    let full = search(&w.house, "bo", "app", &["kiln"])?;
    let mut newest: Vec<i64> = more.iter().rev().copied().collect();
    newest.extend([w.log, w.far]);
    assert_eq!(connected_numbers(&full), newest, "{full:?}");
    Ok(())
}

// A4: `kioku thing` counts and lists the memories that name the thing by a mention or by their text, each once, the
// newest first; not one the caller does not see; and once a thing of yard has the alias too, not the memory of yard
// that names it only by that alias, now shared.
#[test]
fn thing_lists_the_memories_whose_text_names_it() -> TestResult {
    let w = world()?;
    note(
        &w.house,
        "ana",
        "personal",
        "Private oven",
        "The big oven at night.",
    )?;
    let out = w.house.shows("bo", "app", &["kiln"])?;
    assert_eq!(memories_head(&out), "memories (5):", "{out:?}");
    assert_eq!(
        memory_numbers(&out),
        [w.log, w.both, w.far, w.oven, w.text],
        "{out:?}"
    );
    let crane = w
        .house
        .shows("bo", "app", &["dock crane", "--drawer", "yard"])?;
    assert_eq!(memories_head(&crane), "memories: none", "{crane:?}");
    let furnace = w
        .house
        .thing("yard", "Old Furnace", "old furnace", "machine", "bo")?;
    w.house.alias(&furnace, "Big Oven", "big oven", None)?;
    let shared = w.house.shows("bo", "app", &["kiln"])?;
    assert_eq!(
        memory_numbers(&shared),
        [w.log, w.both, w.oven, w.text],
        "{shared:?}"
    );
    Ok(())
}

// A5: none of the three writes: the rows of the memories and of the map are the same before and after.
#[test]
fn reading_what_a_text_names_writes_nothing() -> TestResult {
    let w = world()?;
    let mentions = w.house.cell("SELECT count(*) FROM mention")?;
    let before = w.house.fingerprint()?;
    search(&w.house, "bo", "app", &["kiln"])?;
    search(&w.house, "bo", "app", &["firing"])?;
    w.house.shows("bo", "app", &["kiln"])?;
    w.house.shows("bo", "app", &["pump"])?;
    assert_eq!(w.house.fingerprint()?, before);
    assert_eq!(w.house.cell("SELECT count(*) FROM mention")?, mentions);
    assert_eq!(
        w.house.cell(&format!(
            "SELECT count(*) FROM mention WHERE thing = {}",
            w.kiln
        ))?,
        "2"
    );
    Ok(())
}

// A6: a thing of a drawer that is neither the drawer of the memory nor home is not named by the text of that memory:
// not in `names:`, not in `connected by the map:`, not in the memories of `kioku thing`.
#[test]
fn a_thing_of_another_drawer_is_not_named_by_the_text() -> TestResult {
    let w = world()?;
    let near = note(
        &w.house,
        "bo",
        "yard",
        "Lift grease",
        "The harbour lift was greased.",
    )?;
    let away = note(
        &w.house,
        "bo",
        "app",
        "Lift seen",
        "We saw the harbour lift from the road.",
    )?;
    let out = search(&w.house, "bo", "app", &["dock", "crane"])?;
    assert_eq!(connected_numbers(&out), [near], "{out:?}");
    let seen = search(&w.house, "bo", "app", &["seen"])?;
    assert_eq!(numbers(&seen).first(), Some(&away), "{seen:?}");
    assert!(names_under(&seen, away).is_empty(), "{seen:?}");
    let crane = w
        .house
        .shows("bo", "app", &["dock crane", "--drawer", "yard"])?;
    assert_eq!(memory_numbers(&crane), [near], "{crane:?}");
    Ok(())
}

// A7: the library says, in the pages where search, thing and the map are explained, that a memory names a thing by a
// mention or by its text (a line that goes on in the next one is read as one). Each of those pages is one section, The
// map, Searching and Seeing a thing, with no section below it: the page is read only when its title is that one.
#[test]
fn the_library_says_that_the_reading_places_read_the_text() -> TestResult {
    let page = |file: &str, title: &str| -> Res<String> {
        let path = format!("{}/../../docs/{file}", env!("CARGO_MANIFEST_DIR"));
        let text =
            std::fs::read_to_string(&path).map_err(|error| format!("no page {file}: {error}"))?;
        assert!(
            text.starts_with(&format!("# {title}\n")),
            "{file} is not the page {title}"
        );
        assert!(!text.contains("\n## "), "{file} is cut in sections");
        Ok(text.replace("\n  ", " "))
    };
    let map = page("concepts/map.md", "The map")?;
    assert!(
        map.contains("`search` (its `names:` line and `connected by the map:`) and `kioku thing` read both ways"),
        "the map"
    );
    let searching = page("guides/search.md", "Searching")?;
    for piece in [
        "says the things of the map it names, by a mention or by its text,",
        "but name a thing of the blocks above, by a mention or by their text",
    ] {
        assert!(searching.contains(piece), "Searching lacks: {piece}");
    }
    assert!(!searching.contains("says the things of the map it mentions"));
    let thing = page("guides/things.md", "Seeing a thing")?;
    assert!(
        thing.contains("the memories that name the thing, by a mention or by their text,"),
        "Seeing a thing"
    );
    Ok(())
}
