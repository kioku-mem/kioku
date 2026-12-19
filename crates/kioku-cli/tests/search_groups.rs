//! A group of words joined by signs (`3-dec`, `2031-02-07`, `docs/notes.md`) is looked for as one phrase: the words of
//! the group, one after the other and in that order. The answer shows the group as it was typed, and the same cut
//! holds in every place a search looks.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, World, area, child, go, lesson, open_in, owner, world};
use harness::{Out, numbers};

/// The memories of the drawer `motos`, by the name each test uses.
const BODIES: [(&str, &str, &str); 18] = [
    ("dash", "Meeting one", "We meet on 3-dec at noon."),
    ("space", "Meeting two", "We meet on 3 dec at noon."),
    ("slash", "Meeting three", "We meet on 3/dec at noon."),
    ("reversed", "Meeting four", "We meet on dec 3 at noon."),
    ("only3", "Room note", "Room 3 is free at noon."),
    ("onlydec", "Report note", "The dec report is ready at noon."),
    ("date7", "Log one", "Dated 2031-02-07 in the log."),
    ("date8", "Log two", "Dated 2031-02-08 in the log."),
    ("house", "Id one", "The id house-0abc is in the log."),
    ("house_back", "Id two", "The id 0abc house is in the log."),
    ("path", "Docs one", "See docs/notes.md for details."),
    ("path_back", "Docs two", "See notes/docs.md for details."),
    ("long_first", "Yard one", "the relocation stock list"),
    ("long_last", "Yard two", "stock relocated yard list"),
    ("long_wrong", "Yard three", "yard stock relocation list"),
    ("printers", "Red one", "the red printers are here"),
    ("printer", "Red two", "the red printer is here"),
    (
        "capitals",
        "Docs three",
        "See Docs/Notes.md for details, again.",
    ),
];

struct Corpus {
    world: World,
    numbers: Vec<(&'static str, i64)>,
}

impl Corpus {
    /// The numbers of the named memories, in order.
    fn of(&self, names: &[&str]) -> Vec<i64> {
        let mut found: Vec<i64> = names
            .iter()
            .filter_map(|name| self.numbers.iter().find(|(own, _)| own == name))
            .map(|(_, number)| *number)
            .collect();
        found.sort_unstable();
        found
    }

    /// The numbers of the memories that a search as `bo` in the drawer `motos` shows, in order.
    fn found(&self, args: &[&str]) -> Res<Vec<i64>> {
        let mut found = numbers(&self.ask(args)?);
        found.sort_unstable();
        Ok(found)
    }

    fn ask(&self, args: &[&str]) -> Res<Out> {
        go(
            &self.world.sandbox,
            Some("bo"),
            Some(&self.world.motos),
            0,
            args,
        )
    }

    fn search(&self, words: &[&str]) -> Res<Vec<i64>> {
        let mut args = vec!["search", "--limit", "50", "--"];
        args.extend_from_slice(words);
        self.found(&args)
    }
}

fn saved_number(out: &Out) -> Res<i64> {
    let digits = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .ok_or("the answer of save has no number")?;
    Ok(digits.parse()?)
}

fn corpus() -> Res<Corpus> {
    let world = world()?;
    let mut numbers = Vec::new();
    for (name, title, body) in BODIES {
        let out = go(
            &world.sandbox,
            Some("ana"),
            Some(&world.motos),
            0,
            &["save", "--kind", "lesson", "--", title, body],
        )?;
        numbers.push((name, saved_number(&out)?));
    }
    Ok(Corpus { world, numbers })
}

fn first_line(out: &Out) -> &str {
    out.stdout.lines().next().unwrap_or_default()
}

fn last_line(out: &Out) -> &str {
    out.stdout.lines().last().unwrap_or_default()
}

// two words joined by a sign are the words of a phrase: `3-dec` finds `3-dec`, `3 dec` and `3/dec`, and does not
// find `dec 3`, a lone `3` or a lone `dec`.
#[test]
fn a_group_of_two_words_finds_them_one_after_the_other_in_that_order() -> Res<()> {
    let c = corpus()?;
    assert_eq!(c.search(&["3-dec"])?, c.of(&["dash", "space", "slash"]));
    assert_eq!(c.search(&["3/dec"])?, c.of(&["dash", "space", "slash"]));
    assert_eq!(c.search(&["dec-3"])?, c.of(&["reversed"]));
    Ok(())
}

// three or more words: a date, an id and a path.
#[test]
fn a_group_of_three_words_finds_the_three_in_a_row() -> Res<()> {
    let c = corpus()?;
    assert_eq!(c.search(&["2031-02-07"])?, c.of(&["date7"]));
    assert_eq!(c.search(&["2031-02-08"])?, c.of(&["date8"]));
    assert_eq!(c.search(&["house-0abc"])?, c.of(&["house"]));
    assert_eq!(c.search(&["docs/notes.md"])?, c.of(&["path", "capitals"]));
    Ok(())
}

// each word of a group follows the rule of the seven letters: a word of more than seven letters is looked for by its
// first seven, at the end of the group, at the start and in the middle; a word of seven letters or fewer is whole.
#[test]
fn every_word_of_a_group_is_cut_to_seven_letters_where_it_stands() -> Res<()> {
    let c = corpus()?;
    assert_eq!(c.search(&["relocating-stock"])?, c.of(&["long_first"]));
    assert_eq!(
        c.search(&["stock-relocating"])?,
        c.of(&["long_last", "long_wrong"])
    );
    assert_eq!(c.search(&["stock-relocating-yard"])?, c.of(&["long_last"]));
    assert_eq!(c.search(&["red-printer"])?, c.of(&["printer"]));
    assert_eq!(c.search(&["red-printers"])?, c.of(&["printer", "printers"]));
    Ok(())
}

// a blank inside an argument separates groups, as a blank between arguments does; two arguments are two groups.
#[test]
fn a_blank_inside_an_argument_separates_groups() -> Res<()> {
    let c = corpus()?;
    let both = c.of(&["dash", "space", "slash", "date7"]);
    assert_eq!(c.search(&["3-dec 2031-02-07"])?, both);
    assert_eq!(c.search(&["3-dec", "2031-02-07"])?, both);
    assert_eq!(c.search(&["  3-dec \t 2031-02-07  "])?, both);
    let apart = c.ask(&["search", "--", "3 dec"])?;
    assert_eq!(
        first_line(&apart),
        "search for \"3\" or \"dec\" in the whole house, drawer motos weighted"
    );
    let words = c.search(&["3 dec"])?;
    assert_eq!(
        words,
        c.of(&["dash", "space", "slash", "reversed", "only3", "onlydec"])
    );
    Ok(())
}

// a group that is written again, in the same signs or in others, is looked for once.
#[test]
fn a_repeated_group_is_left_out() -> Res<()> {
    let c = corpus()?;
    for words in [
        &["3-dec", "3-dec"][..],
        &["3-dec", "3/dec"],
        &["3-DEC 3-dec"],
        &["3-dec", "3_dec"],
    ] {
        let mut args = vec!["search", "--"];
        args.extend_from_slice(words);
        let out = c.ask(&args)?;
        assert_eq!(
            first_line(&out),
            "search for \"3-dec\" in the whole house, drawer motos weighted",
            "{words:?}"
        );
        assert_eq!(numbers(&out).len(), 3, "{words:?}");
    }
    Ok(())
}

// groups and loose words are still joined with OR.
#[test]
fn a_group_and_a_loose_word_are_joined_with_or() -> Res<()> {
    let c = corpus()?;
    assert_eq!(
        c.search(&["3-dec", "log"])?,
        c.of(&[
            "dash",
            "space",
            "slash",
            "date7",
            "date8",
            "house",
            "house_back"
        ])
    );
    assert_eq!(
        c.search(&["3-dec", "report"])?,
        c.of(&["dash", "space", "slash", "onlydec"])
    );
    Ok(())
}

// the first line shows each group as it was typed, with its signs, and not its words one by one.
#[test]
fn the_first_line_shows_each_group_as_it_was_typed() -> Res<()> {
    let c = corpus()?;
    let out = c.ask(&["search", "--", "3-dec", "Docs/Notes.md", "log"])?;
    assert_eq!(
        first_line(&out),
        "search for \"3-dec\" or \"docs/notes.md\" or \"log\" in the whole house, drawer motos weighted"
    );
    let all = go(
        &c.world.sandbox,
        Some("bo"),
        None,
        0,
        &["search", "--all", "--", "2031-02-07"],
    )?;
    assert_eq!(
        first_line(&all),
        "search for \"2031-02-07\" in the whole house, drawer home weighted"
    );
    let drawer = go(
        &c.world.sandbox,
        Some("bo"),
        None,
        0,
        &["search", "--drawer", "motos", "--", "2031-02-07"],
    )?;
    assert_eq!(
        first_line(&drawer),
        "search for \"2031-02-07\" in drawer motos"
    );
    let nothing = c.ask(&["search", "--", "9-zzz"])?;
    assert_eq!(
        first_line(&nothing),
        "search for \"9-zzz\" in the whole house, drawer motos weighted"
    );
    assert!(nothing.stdout.contains("nothing found"), "{nothing:?}");
    Ok(())
}

// the last line gives the command with `--limit`; run as it stands, it looks for the same.
#[test]
fn the_last_line_repeats_the_search_so_that_it_looks_for_the_same() -> Res<()> {
    let c = corpus()?;
    let out = c.ask(&["search", "--limit", "1", "--", "3-dec", "log"])?;
    let line = last_line(&out);
    let wanted = "more; see them with: kioku search --all --limit 7 -- '3-dec' log";
    assert!(line.ends_with(wanted), "{line}");
    let again = unquote(line.split_once(": kioku ").map_or("", |(_, rest)| rest));
    let args: Vec<&str> = again.iter().map(String::as_str).collect();
    let whole = c.ask(&args)?;
    assert_eq!(numbers(&whole).len(), 7, "{whole:?}");
    assert_eq!(
        first_line(&whole),
        "search for \"3-dec\" or \"log\" in the whole house, drawer motos weighted"
    );
    assert_eq!(c.search(&["3-dec", "log"])?, {
        let mut shown = numbers(&whole);
        shown.sort_unstable();
        shown
    });
    let accents = c.ask(&["search", "--limit", "1", "--", "log", "caf\u{e9}"])?;
    assert!(
        last_line(&accents).ends_with("-- log caf\u{e9}"),
        "{accents:?}"
    );
    Ok(())
}

/// The words of a command line as a terminal reads them, for the simple quotes this program writes.
fn unquote(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in line.chars() {
        match c {
            '\'' => {
                quoted = !quoted;
                started = true;
            }
            ' ' if !quoted => {
                if started {
                    words.push(std::mem::take(&mut current));
                }
                started = false;
            }
            other => {
                current.push(other);
                started = true;
            }
        }
    }
    if started {
        words.push(current);
    }
    words
}

// what is typed is still only text: quotes, stars, brackets and the words of the index syntax inside a group
// are signs between words.
#[test]
fn the_signs_of_a_group_never_act_as_the_syntax_of_the_index() -> Res<()> {
    let c = corpus()?;
    let dec = c.of(&["dash", "space", "slash"]);
    for typed in [
        "3\"-dec",
        "3*-dec",
        "3-*dec",
        "(3)-dec",
        "3--dec",
        "-3-dec-",
        "3-\"dec\"*",
        "3^dec",
    ] {
        assert_eq!(c.search(&[typed])?, dec, "{typed}");
    }
    let out = c.ask(&["search", "--", "NEAR(3-dec", "AND", "OR)"])?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

/// A house with, in the drawer `motos`, a memory, a task, a jot and a memory of a common area that say `3-dec`, and
/// in the personal drawer a memory, a jot and a task that say `7-mar`.
struct Places {
    world: World,
    memory: String,
    common: String,
    task: String,
}

fn places() -> Res<Places> {
    let w = world()?;
    let s = &w.sandbox;
    let added = s
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let a = area(
        s,
        Some(&w.shop),
        "Everything the next client needs",
        "Clients",
    )?;
    let area_task = child(s, &a, "How a client is handled")?;
    let common = lesson(
        s,
        &area_task,
        "Client calendar",
        "Every client visit of 3-dec is kept by the area.",
    )?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    let saved = go(
        s,
        Some("ana"),
        Some(&w.motos),
        0,
        &[
            "save",
            "--kind",
            "lesson",
            "--",
            "Bikes calendar",
            "The bikes leave on 3-dec at dawn.",
        ],
    )?;
    let task = open_in(s, &w.motos, "Yard visit set for 3-dec")?;
    let jot = go(
        s,
        Some("wil"),
        Some(&w.motos),
        0,
        &["jot", "The van leaves on 3 dec"],
    )?;
    assert!(jot.stdout.starts_with("jotted #"), "{jot:?}");
    go(
        s,
        Some("kai"),
        None,
        0,
        &[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "--",
            "Private visit",
            "A visit on 7-mar, only mine.",
        ],
    )?;
    go(
        s,
        Some("kai"),
        None,
        0,
        &["jot", "--drawer", "personal", "visit of 7 mar, quietly"],
    )?;
    go(
        s,
        Some("kai"),
        None,
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "x",
            "--",
            "Visit planned for 7-mar",
        ],
    )?;
    Ok(Places {
        world: w,
        memory: saved_number(&saved)?.to_string(),
        common,
        task,
    })
}

fn has_line(out: &Out, start: &str) -> bool {
    out.stdout.lines().any(|line| line.starts_with(start))
}

// one group finds, at the same time, a memory, a memory of a common area, a task and a jot of the drawer.
#[test]
fn a_group_finds_a_memory_a_common_memory_a_task_and_a_jot() -> Res<()> {
    let p = places()?;
    let out = go(
        &p.world.sandbox,
        Some("bo"),
        Some(&p.world.motos),
        0,
        &["search", "--", "3-dec"],
    )?;
    assert!(has_line(&out, &format!("#{} | ", p.memory)), "{out:?}");
    assert!(has_line(&out, &format!("#{} | ", p.common)), "{out:?}");
    assert_eq!(
        out.stdout
            .lines()
            .filter(|line| line.starts_with(&format!("#{} | ", p.common)))
            .count(),
        1,
        "{out:?}"
    );
    assert!(has_line(&out, &format!("{} | ", p.task)), "{out:?}");
    assert!(has_line(&out, "jot #"), "{out:?}");
    assert!(!out.stdout.contains("nothing found"), "{out:?}");
    let reversed = go(
        &p.world.sandbox,
        Some("bo"),
        Some(&p.world.motos),
        0,
        &["search", "--", "dec-3"],
    )?;
    assert!(reversed.stdout.contains("nothing found"), "{reversed:?}");
    Ok(())
}

// the lines that count what is left, for the tasks and for the jots, repeat the group so that it looks for the same.
#[test]
fn the_lines_of_more_tasks_and_more_jots_repeat_the_group() -> Res<()> {
    let p = places()?;
    let s = &p.world.sandbox;
    open_in(s, &p.world.motos, "Paint the fence before 3-dec")?;
    go(
        s,
        Some("wil"),
        Some(&p.world.motos),
        0,
        &["jot", "Another jot of 3-dec"],
    )?;
    let out = go(
        s,
        Some("bo"),
        Some(&p.world.motos),
        0,
        &["search", "--limit", "1", "--", "3-dec"],
    )?;
    assert!(
        has_line(
            &out,
            "1 more task; see them with: kioku search --all --limit 2 -- '3-dec'"
        ),
        "{out:?}"
    );
    assert!(
        has_line(
            &out,
            "1 more jot; see them with: kioku search --all --limit 2 -- '3-dec'"
        ),
        "{out:?}"
    );
    Ok(())
}

// when nothing else is found, the count of the personal drawer uses the same phrase, and the command it gives finds
// what it counts.
#[test]
fn the_count_of_the_personal_drawer_counts_the_group_as_a_phrase() -> Res<()> {
    let p = places()?;
    let s = &p.world.sandbox;
    let old = s.house().join("clients-old").join("yard");
    let silent = go(s, Some("bo"), Some(&old), 0, &["search", "--", "7-mar"])?;
    assert!(!silent.stdout.contains("personal drawer"), "{silent:?}");
    let out = go(s, Some("kai"), Some(&old), 0, &["search", "--", "7-mar"])?;
    assert!(
        has_line(
            &out,
            "note: 3 in the personal drawer: kioku search --drawer personal -- '7-mar'"
        ),
        "{out:?}"
    );
    let reversed = go(s, Some("kai"), Some(&old), 0, &["search", "--", "mar-7"])?;
    assert!(!reversed.stdout.contains("personal drawer"), "{reversed:?}");
    let own = go(
        s,
        Some("kai"),
        None,
        0,
        &["search", "--drawer", "personal", "--", "7-mar"],
    )?;
    assert!(own.stdout.contains("Private visit"), "{own:?}");
    assert!(own.stdout.contains("Visit planned for 7-mar"), "{own:?}");
    assert!(own.stdout.contains("jot #"), "{own:?}");
    Ok(())
}

// with the splitter of three letters the words of a group are looked for one by one, joined with OR, in any order; the
// first line still shows the group.
#[test]
fn with_the_trigram_splitter_a_group_is_looked_for_word_by_word() -> Res<()> {
    let c = corpus()?;
    owner(
        &c.world.sandbox,
        &["admin", "search", "tokenizer", "trigram"],
    )?;
    let out = c.ask(&["search", "--limit", "50", "--", "3-dec"])?;
    assert_eq!(
        first_line(&out),
        "search for \"3-dec\" in the whole house, drawer motos weighted"
    );
    let mut found = numbers(&out);
    found.sort_unstable();
    assert_eq!(
        found,
        c.of(&["dash", "space", "slash", "reversed", "onlydec"])
    );
    let spaced = c.search(&["3", "dec"])?;
    assert_eq!(spaced, found);
    owner(
        &c.world.sandbox,
        &["admin", "search", "tokenizer", "unicode61"],
    )?;
    assert_eq!(c.search(&["3-dec"])?, c.of(&["dash", "space", "slash"]));
    Ok(())
}

// with the splitter of three letters a group of words of three letters or more is still looked for word by word: a group
// is not a phrase there, so `printer-red` finds both orders.
#[test]
fn with_the_trigram_splitter_the_words_of_a_group_come_in_any_order() -> Res<()> {
    let c = corpus()?;
    assert!(c.search(&["printer-red"])?.is_empty());
    owner(
        &c.world.sandbox,
        &["admin", "search", "tokenizer", "trigram"],
    )?;
    let found = c.search(&["printer-red"])?;
    assert!(found.contains(&c.of(&["printer"])[0]), "{found:?}");
    assert!(found.contains(&c.of(&["printers"])[0]), "{found:?}");
    Ok(())
}

// the limit of 32 words counts the words of every group, and a group that does not fit is cut to the words that do,
// and the answer says that some were left out.
#[test]
fn the_limit_of_words_counts_the_words_of_every_group() -> Res<()> {
    let c = corpus()?;
    let mut fillers: Vec<String> = (1..=31).map(|n| format!("zq{n}")).collect();
    fillers.push("noon-room-zzzz".to_owned());
    let mut args = vec!["search", "--limit", "50", "--"];
    args.extend(fillers.iter().map(String::as_str));
    let out = c.ask(&args)?;
    assert!(out.stdout.contains("left out"), "{out:?}");
    assert!(
        first_line(&out).ends_with("or \"noon\" in the whole house, drawer motos weighted"),
        "{out:?}"
    );
    let mut found = numbers(&out);
    found.sort_unstable();
    assert_eq!(
        found,
        c.of(&["dash", "space", "slash", "reversed", "only3", "onlydec"])
    );
    let pairs: Vec<String> = (1..=20).map(|n| format!("a{n:02}-b{n:02}")).collect();
    let mut args = vec!["search", "--"];
    args.extend(pairs.iter().map(String::as_str));
    let many = c.ask(&args)?;
    assert!(many.stdout.contains("\"a16-b16\""), "{many:?}");
    assert!(!many.stdout.contains("\"a17-b17\""), "{many:?}");
    assert!(many.stdout.contains("left out"), "{many:?}");
    Ok(())
}

// what lies between the words of a group is shown as typed, except what could act on a terminal, which is a hyphen;
// the signs around a group are not part of it; a word is cut at 100 letters; a mark that stands alone is a sign.
#[test]
fn the_group_is_shown_clean_and_a_word_is_cut_at_a_hundred_letters() -> Res<()> {
    let c = corpus()?;
    let controlled = c.ask(&["search", "--", "3\u{1b}dec"])?;
    assert_eq!(
        first_line(&controlled),
        "search for \"3-dec\" in the whole house, drawer motos weighted"
    );
    let wrapped = c.ask(&["search", "--", "(3-dec)"])?;
    assert_eq!(
        first_line(&wrapped),
        "search for \"3-dec\" in the whole house, drawer motos weighted"
    );
    let long = "x".repeat(101);
    let cut = c.ask(&["search", "--", &long])?;
    assert!(
        cut.stdout.contains(&format!("\"{}\"", "x".repeat(100))),
        "{cut:?}"
    );
    assert!(cut.stdout.contains("left out"), "{cut:?}");
    assert_eq!(
        c.search(&["3-\u{301}-dec"])?,
        c.of(&["dash", "space", "slash"])
    );
    let alone = c.ask(&["search", "--", "dec", "\u{301}"])?;
    assert_eq!(
        first_line(&alone),
        "search for \"dec\" in the whole house, drawer motos weighted"
    );
    Ok(())
}
