//! `kioku search` as the reading door: it looks in the whole house with the drawer of the folder weighing more, starts
//! with the things of the map that the words name, prints the memories whole within a budget of letters, says what
//! each memory names, and adds the memories that the map connects to the things named. Nothing the caller cannot see
//! is counted or named.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::{Out, TestResult, numbers};
use seeing::{Res, Seeing};

/// Saves a memory with its own body as `agent` in `drawer` and gives its number.
fn note(house: &Seeing, agent: &str, drawer: &str, title: &str, body: &str) -> Res<i64> {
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
    Ok(digits.parse()?)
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

/// Writes a live cable by hand, from a memory.
fn cable(house: &Seeing, (from, kind, to): (&str, &str, &str), memory: i64) -> TestResult {
    let agent =
        if house.cell(&format!("SELECT drawer FROM memory WHERE id = {memory}"))? == "personal" {
            "ana"
        } else {
            "bo"
        };
    house.sql(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) VALUES ({from}, '{kind}', {to}, \
         'done', {memory}, (SELECT substr(body, 1, 12) FROM memory WHERE id = {memory}), (SELECT substr(created_at, 1, 10) FROM memory WHERE id = {memory}), '{agent}')"
    ))
}

/// The lines of the answer that come after `head` and before the first blank-free line that does not start with `#`.
fn block_after(out: &Out, head: &str) -> Vec<String> {
    out.stdout
        .lines()
        .skip_while(|line| *line != head)
        .skip(1)
        .take_while(|line| line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

struct World {
    house: Seeing,
    kiln: String,
    source: i64,
    direct: i64,
    by_mixer: i64,
    by_crane: i64,
    belts: i64,
}

/// A map: Kiln (a machine of home, alias Big Oven), Glaze Mixer (a program of app) that runs on it (done and on trial),
/// Dock Crane (a machine of yard) that uses it, ten parts of app that are part of it, Drying Room (a site of app) that
/// was in it by a cable now retired, Tool Shed in app and in yard, and Vault (a personal paper) that lives in it by a
/// personal memory. The source memory says the words; the others do not, and each names a thing.
fn world() -> Res<World> {
    let house = Seeing::new()?;
    let source = note(
        &house,
        "bo",
        "app",
        "Kiln wiring",
        "Glaze Mixer runs on the kiln.",
    )?;
    let kiln = house.thing(&house.home, "Kiln", "kiln", "machine", "bo")?;
    house.alias(&kiln, "Big Oven", "big oven", None)?;
    let mixer = house.thing("app", "Glaze Mixer", "glaze mixer", "program", "bo")?;
    let crane = house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    house.thing("app", "Drying Room", "drying room", "site", "bo")?;
    let vault = house.thing("personal", "Vault", "vault", "paper", "ana")?;
    cable(&house, (&mixer, "runs_on", &kiln), source)?;
    cable(&house, (&crane, "uses", &kiln), source)?;
    house.sql(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) SELECT from_thing, kind, \
         to_thing, 'trial', memory, phrase, said_on, agent FROM cable WHERE from_thing = {mixer}"
    ))?;
    let room = house.cell("SELECT id FROM thing WHERE plain = 'drying room'")?;
    cable(&house, (&room, "located_in", &kiln), source)?;
    house.sql(&format!(
        "UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'bo' WHERE from_thing = {room}"
    ))?;
    house.thing("app", "Tool Shed", "tool shed", "site", "bo")?;
    house.thing("yard", "Tool Shed", "tool shed", "site", "bo")?;
    house.mention(source, &kiln)?;
    house.mention(source, &mixer)?;
    for n in 1..=10 {
        let part = house.thing(
            "app",
            &format!("Part {n:02}"),
            &format!("part {n:02}"),
            "program",
            "bo",
        )?;
        cable(&house, (&part, "part_of", &kiln), source)?;
        house.mention(source, &part)?;
    }
    let direct = note(
        &house,
        "bo",
        &house.home,
        "Oven temperature log",
        "Readings of the week.",
    )?;
    house.mention(direct, &kiln)?;
    let by_mixer = note(
        &house,
        "bo",
        "app",
        "Mixer speed settings",
        "Slow for the first glaze.",
    )?;
    house.mention(by_mixer, &mixer)?;
    let by_crane = note(
        &house,
        "bo",
        "yard",
        "Crane maintenance",
        "Grease every month.",
    )?;
    house.mention(by_crane, &crane)?;
    let humid = note(&house, "bo", "app", "Room humidity", "Dry air.")?;
    house.mention(humid, &room)?;
    let belts = note(&house, "bo", "yard", "Spare belts", "Two in the box.")?;
    house.mention(belts, &mixer)?;
    let secret = note(&house, "ana", "personal", "Vault notes", "Kept away.")?;
    house.mention(secret, &kiln)?;
    house.mention(secret, &vault)?;
    cable(&house, (&vault, "lives_in", &kiln), secret)?;
    Ok(World {
        house,
        kiln,
        source,
        direct,
        by_mixer,
        by_crane,
        belts,
    })
}

// S1: with no option the search looks in the whole house, and the match of a memory of the drawer of the folder counts
// a quarter better: it goes first among equals, and a clearly better match of another drawer goes before it; the first
// line says so; --all is the same; --drawer looks only there; outside every drawer there is no weight; the personal
// drawer never comes without being asked for.
#[test]
fn a_search_looks_in_the_whole_house_and_the_drawer_of_the_folder_weighs_more() -> TestResult {
    let house = Seeing::new()?;
    let app = note(&house, "bo", "app", "Gamma in app", "gamma body")?;
    let yard = note(&house, "bo", "yard", "Gamma in yard", "gamma body")?;
    let home = note(&house, "bo", &house.home, "Gamma in home", "gamma body")?;
    note(&house, "ana", "personal", "Gamma in personal", "gamma body")?;
    let inside = search(&house, "bo", "app", &["gamma"])?;
    let first = inside.stdout.lines().next().unwrap_or_default();
    assert_eq!(
        first,
        "search for \"gamma\" in the whole house, drawer app weighted"
    );
    assert_eq!(numbers(&inside), [app, home, yard], "{inside:?}");
    let all = search(&house, "bo", "app", &["--all", "gamma"])?;
    assert_eq!(all.stdout, inside.stdout);
    let only = search(&house, "bo", "app", &["--drawer", "yard", "gamma"])?;
    assert_eq!(numbers(&only), [yard], "{only:?}");
    assert_eq!(
        only.stdout.lines().next(),
        Some("search for \"gamma\" in drawer yard")
    );
    let outside = search(&house, "ana", "outside", &["gamma"])?;
    assert_eq!(numbers(&outside), [home, yard, app], "{outside:?}");
    let near = note(&house, "bo", "app", "Delta note", "delta body")?;
    let best = note(&house, "bo", "yard", "Delta epsilon", "delta epsilon")?;
    let weighed = search(&house, "bo", "app", &["delta", "epsilon"])?;
    assert_eq!(numbers(&weighed), [best, near], "{weighed:?}");
    Ok(())
}

// S2: a word or a run of words that names a thing the caller sees starts the answer with its block: the header of
// `kioku thing`, its live cables by kind with the names of the other side (40 at most, F5, then `and N more`), and the
// command that shows all of it; at most three things; a word that names nothing brings no block; when no memory
// matches, one line under the blocks says so.
#[test]
fn the_things_the_words_name_come_first_with_their_cables() -> TestResult {
    let w = world()?;
    let out = search(&w.house, "bo", "app", &["kiln"])?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    let home = &w.house.home;
    assert_eq!(
        lines.get(1).copied(),
        Some(format!("thing Kiln | machine | drawer {home}").as_str()),
        "{out:?}"
    );
    let block: Vec<&str> = lines
        .iter()
        .skip(2)
        .take_while(|line| line.starts_with("  "))
        .copied()
        .collect();
    assert_eq!(
        block,
        [
            "  uses Kiln: Dock Crane",
            "  runs_on Kiln: Glaze Mixer",
            "  part_of Kiln: Part 01, Part 02, Part 03, Part 04, Part 05, Part 06, Part 07, Part 08, Part 09, Part 10",
            &format!("  all of it: kioku thing 'Kiln:machine' --drawer {home} --all-cables"),
        ],
        "{out:?}"
    );
    assert!(!out.stdout.contains("Vault"), "{out:?}");
    let many = search(
        &w.house,
        "bo",
        "app",
        &[
            "glaze", "mixer", "big", "oven", "dock", "crane", "drying", "room",
        ],
    )?;
    let heads: Vec<&str> = many
        .stdout
        .lines()
        .filter(|line| line.starts_with("thing "))
        .collect();
    assert_eq!(
        heads,
        [
            "thing Glaze Mixer | program | drawer app",
            &format!("thing Kiln | machine | drawer {home}"),
            "thing Dock Crane | machine | drawer yard",
        ],
        "{many:?}"
    );
    let twice = search(&w.house, "bo", "app", &["big", "oven", "kiln"])?;
    assert_eq!(twice.stdout.matches("\nthing ").count(), 1, "{twice:?}");
    let shed = search(&w.house, "bo", "yard", &["tool", "shed"])?;
    let sheds: Vec<&str> = shed
        .stdout
        .lines()
        .filter(|line| line.starts_with("thing "))
        .collect();
    assert_eq!(
        sheds,
        [
            "thing Tool Shed | site | drawer yard",
            "thing Tool Shed | site | drawer app"
        ],
        "{shed:?}"
    );
    assert!(!shed.stdout.contains("nothing found"), "{shed:?}");
    let shed_lines: Vec<&str> = shed.stdout.lines().collect();
    let last = shed_lines
        .iter()
        .rposition(|line| line.starts_with("  all of it: "))
        .unwrap_or(usize::MAX);
    assert_eq!(
        shed_lines.get(last.saturating_add(1)).copied(),
        Some("no memory matches the words"),
        "{shed:?}"
    );
    assert!(!out.stdout.contains("no memory matches"), "{out:?}");
    let none = search(&w.house, "bo", "app", &["wiring"])?;
    assert!(!none.stdout.contains("\nthing "), "{none:?}");
    Ok(())
}

/// A body of `letters` letters that starts with the word `glaze` and ends with `tail`.
fn body(letters: usize, tail: &str) -> String {
    let mut text = String::from("glaze");
    while text.len().saturating_add(tail.len()).saturating_add(1) < letters {
        text.push_str(" lorem");
    }
    text.push(' ');
    text.push_str(tail);
    text
}

// S3: each memory comes whole while the bodies stay within 6000 letters; the first is whole up to 3000 letters and
// cut there; one that does not fit comes as its header only, under the line that says these are titles; `cut here`
// never comes under a memory printed whole.
#[test]
fn the_memories_come_whole_within_a_budget_of_letters() -> TestResult {
    let house = Seeing::new()?;
    let long = note(&house, "bo", "app", "First glaze", &body(3500, "tailfirst"))?;
    note(
        &house,
        "bo",
        &house.home,
        "Second glaze",
        &body(1200, "tailone"),
    )?;
    note(
        &house,
        "bo",
        &house.home,
        "Third glaze",
        &body(1200, "tailtwo"),
    )?;
    let big = note(
        &house,
        "bo",
        &house.home,
        "Fourth glaze",
        &body(4000, "tailbig"),
    )?;
    let out = search(&house, "bo", "app", &["glaze"])?;
    assert_eq!(numbers(&out).first(), Some(&long), "{out:?}");
    assert!(!out.stdout.contains("tailfirst"), "{out:?}");
    assert_eq!(out.stdout.matches("cut here").count(), 1, "{out:?}");
    assert!(
        out.stdout.contains(&format!(
            "  cut here; read all of it with: kioku show {long}"
        )),
        "{out:?}"
    );
    let first_body: usize = out
        .stdout
        .lines()
        .skip_while(|line| !line.starts_with(&format!("#{long} ")))
        .skip(1)
        .take_while(|line| line.starts_with('>'))
        .map(|line| line.trim_start_matches('>').trim_start().chars().count())
        .sum();
    assert!((2900..=3000).contains(&first_body), "{first_body}: {out:?}");
    assert!(
        out.stdout.contains("> ") && out.stdout.contains("tailone"),
        "{out:?}"
    );
    assert!(out.stdout.contains("tailtwo"), "{out:?}");
    assert!(!out.stdout.contains("tailbig"), "{out:?}");
    let titles = "titles only, no room for their text here; read one with: kioku show <number>";
    let listed = block_after(&out, titles);
    assert_eq!(listed.len(), 1, "{out:?}");
    assert!(
        listed
            .iter()
            .all(|line| line.starts_with(&format!("#{big} | "))),
        "{out:?}"
    );
    Ok(())
}

// S4: under each whole memory a line `names:` says the things it mentions with their kind, eight at most; a memory that
// mentions none has no such line.
#[test]
fn each_whole_memory_says_which_things_it_names() -> TestResult {
    let w = world()?;
    let out = search(&w.house, "bo", "app", &["wiring", "readings"])?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    let under = |number: i64| -> Vec<&str> {
        lines
            .iter()
            .skip_while(|line| !line.starts_with(&format!("#{number} ")))
            .skip(1)
            .take_while(|line| !line.starts_with('#'))
            .copied()
            .filter(|line| line.starts_with("  names: "))
            .collect()
    };
    assert_eq!(
        under(w.source),
        [
            "  names: Glaze Mixer (program), Kiln (machine), Part 01 (program), Part 02 (program), Part 03 (program), \
          Part 04 (program), Part 05 (program), Part 06 (program), and 4 more"
        ],
        "{out:?}"
    );
    assert_eq!(under(w.direct), ["  names: Kiln (machine)"], "{out:?}");
    let tied = search(&w.house, "tia", "app", &["wiring"])?;
    assert!(
        tied.stdout.lines().any(|line| line
            == "  names: Glaze Mixer (program), Part 01 (program), Part 02 (program), Part 03 (program), \
                Part 04 (program), Part 05 (program), Part 06 (program), Part 07 (program), and 3 more"),
        "{tied:?}"
    );
    let bare = note(
        &w.house,
        "bo",
        "app",
        "Loose words",
        "Nothing named in here.",
    )?;
    let loose = search(&w.house, "bo", "app", &["loose"])?;
    assert_eq!(numbers(&loose), [bare], "{loose:?}");
    assert!(!loose.stdout.contains("names:"), "{loose:?}");
    Ok(())
}

// S5: after the hits, `connected by the map:` brings at most five memories that did not match the words and name a
// thing named in the query itself, newest first, each with the thing that links it; a memory that only names a thing
// one cable away is not brought; nothing the caller cannot see is counted or named, and a caller who cannot see the
// thing gets no block.
#[test]
fn the_map_brings_the_memories_connected_to_what_the_words_name() -> TestResult {
    let w = world()?;
    let out = search(&w.house, "bo", "app", &["kiln"])?;
    let block = block_after(&out, "connected by the map:");
    let shown: Vec<i64> = numbers(&Out {
        code: 0,
        stdout: block.join("\n"),
        stderr: String::new(),
    });
    assert_eq!(shown, [w.direct], "{out:?}");
    assert!(
        block.iter().all(|line| line.ends_with("| names Kiln")),
        "{out:?}"
    );
    for far in [w.by_mixer, w.by_crane, w.belts] {
        assert!(!out.stdout.contains(&format!("#{far} ")), "{out:?}");
    }
    assert!(!out.stdout.contains("Vault"), "{out:?}");
    let mut more = Vec::new();
    // Five loose memories that are not alike, so that the door of `save` lets each one in.
    for (title, body) in [
        ("Glaze notes", "Blue came out thin."),
        ("Shelf plan", "Two more rows by the window."),
        ("Clay order", "Forty bags arrive on Friday."),
        ("Wheel repair", "The belt slips under load."),
        ("Brick count", "Nine hundred left in the yard."),
    ] {
        more.push(note(&w.house, "bo", &w.house.home, title, body)?);
    }
    for number in &more {
        w.house.mention(*number, &w.kiln)?;
    }
    note(&w.house, "ana", "personal", "Newest private", "Kept away.")
        .and_then(|secret| w.house.mention(secret, &w.kiln))?;
    let full = search(&w.house, "bo", "app", &["kiln"])?;
    let block = block_after(&full, "connected by the map:");
    let numbers_shown: Vec<i64> = numbers(&Out {
        code: 0,
        stdout: block.join("\n"),
        stderr: String::new(),
    });
    let newest: Vec<i64> = more.iter().rev().copied().collect();
    assert_eq!(numbers_shown, newest, "{full:?}");
    let hinge = note(&w.house, "bo", "app", "Door hinge", "Oiled.")?;
    w.house.mention(hinge, &w.kiln)?;
    let only = search(&w.house, "bo", "app", &["--drawer", "app", "kiln"])?;
    let block = block_after(&only, "connected by the map:");
    assert_eq!(block.len(), 1, "{only:?}");
    assert!(
        block
            .iter()
            .all(|line| line.starts_with(&format!("#{hinge} "))),
        "{only:?}"
    );
    let room = w
        .house
        .cell("SELECT id FROM thing WHERE plain = 'tool shed' AND drawer = 'app'")?;
    let behind = note(&w.house, "bo", "yard", "Behind the wall", "Out of reach.")?;
    w.house.mention(behind, &room)?;
    let plain = note(&w.house, "bo", "app", "Rake hook", "On the left.")?;
    w.house.mention(plain, &room)?;
    let tied_out = search(&w.house, "tia", "app", &["tool", "shed"])?;
    let block = block_after(&tied_out, "connected by the map:");
    assert_eq!(block.len(), 1, "{tied_out:?}");
    assert!(
        block
            .iter()
            .all(|line| line.starts_with(&format!("#{plain} "))),
        "{tied_out:?}"
    );
    let tied = search(&w.house, "tia", "app", &["kiln"])?;
    assert!(!tied.stdout.contains("connected by the map:"), "{tied:?}");
    assert!(!tied.stdout.contains("thing Kiln"), "{tied:?}");
    Ok(())
}

// S6: the old neighbours (see also), the jots, the tasks and the line of how many more stay.
#[test]
fn the_old_parts_of_the_answer_stay() -> TestResult {
    let house = Seeing::new()?;
    let mut saved = Vec::new();
    for n in 1..=6 {
        saved.push(note(
            &house,
            "bo",
            "app",
            &format!("Sigma {n}"),
            "sigma body",
        )?);
    }
    let other = note(&house, "bo", "app", "Other matter", "unrelated")?;
    let (a, b) = (saved.last().copied().unwrap_or_default(), other);
    let link = house
        .sandbox
        .kioku(&["link", &a.to_string(), &b.to_string()])
        .agent("bo")
        .dir(&house.folder("app"))
        .run()?;
    assert_eq!(link.code, 0, "{link:?}");
    let jot = house
        .sandbox
        .kioku(&["jot", "a sigma jot"])
        .agent("wil")
        .dir(&house.folder("app"))
        .run()?;
    assert_eq!(jot.code, 0, "{jot:?}");
    let open = house
        .sandbox
        .kioku(&["open", "--why", "Because", "--", "Sigma valve"])
        .agent("bo")
        .dir(&house.folder("app"))
        .run()?;
    assert_eq!(open.code, 0, "{open:?}");
    let out = search(&house, "bo", "app", &["sigma"])?;
    assert!(
        out.stdout
            .contains(&format!("  see also #{b}: Other matter")),
        "{out:?}"
    );
    assert!(
        out.stdout.contains("unverified jots, not memories"),
        "{out:?}"
    );
    assert!(out.stdout.contains("tasks:\n"), "{out:?}");
    assert!(
        out.stdout.contains("1 more; see them with: kioku search"),
        "{out:?}"
    );
    Ok(())
}

// S7: --limit says how many memories match at most, five by default.
#[test]
fn the_limit_keeps_its_meaning() -> TestResult {
    let house = Seeing::new()?;
    for n in 1..=7 {
        note(&house, "bo", "app", &format!("Delta {n}"), "delta body")?;
    }
    let plain = search(&house, "bo", "app", &["delta"])?;
    assert_eq!(numbers(&plain).len(), 5, "{plain:?}");
    let two = search(&house, "bo", "app", &["--limit", "2", "delta"])?;
    assert_eq!(numbers(&two).len(), 2, "{two:?}");
    assert!(
        two.stdout
            .contains("5 more; see them with: kioku search --all --limit 7 -- delta"),
        "{two:?}"
    );
    Ok(())
}

// S8: the page of search, Searching, which is one section with no section below it, says the shape of the answer with the
// same words the program prints (a line that goes on in the next one is read as one).
#[test]
fn the_page_of_search_says_the_shape_of_the_answer() -> TestResult {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/guides/search.md"
    ))?;
    assert!(text.starts_with("# Searching\n"), "the page of search");
    assert!(
        !text.contains("\n## "),
        "the page of search is cut in sections"
    );
    let page = text.replace("\n  ", " ");
    for piece in [
        "in the whole house, drawer <id> weighted",
        "its score times 1.25",
        "no memory matches the words",
        "thing <name> | <kind or no kind> | drawer <id>",
        "and <N> more",
        "  all of it: kioku thing",
        "  cut here; read all of it with: kioku show <number>",
        "titles only, no room for their text here; read one with: kioku show <number>",
        "  names: <thing> (<kind>)",
        "connected by the map:",
        "| names <thing>",
        "A memory that only mentions a thing one cable away is not brought",
        "a memory already printed above as a hit is not in it",
    ] {
        assert!(page.contains(piece), "the page lacks: {piece}");
    }
    assert!(!page.contains("Outside a drawer it exits with 1"));
    assert!(!page.contains("then in the rest of the house"));
    assert!(!page.contains("in the room left"));
    Ok(())
}
