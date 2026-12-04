//! A word of the question that is longer than seven letters is looked for by its first seven letters; a shorter one is
//! looked for whole. What a letter is, what stays text, and what the ceilings of a search count.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult, numbers};
use std::error::Error;

const CHINESE_BODY: &str = "\u{51b3}\u{5b9a}\u{4f7f}\u{7528}\u{6570}\u{636e}\u{5e93}\u{6765}\u{4fdd}\u{5b58}\u{8bb0}\u{5fc6}";
const CHINESE_SEVEN: &str = "\u{51b3}\u{5b9a}\u{4f7f}\u{7528}\u{6570}\u{636e}\u{5e93}";
const CHINESE_NINE: &str =
    "\u{51b3}\u{5b9a}\u{4f7f}\u{7528}\u{6570}\u{636e}\u{5e93}\u{6765}\u{4fdd}";
const CYRILLIC_BODY: &str = "\u{444}\u{430}\u{439}\u{43b}\u{44b} \u{43f}\u{435}\u{440}\u{435}\u{438}\u{43c}\u{435}\u{43d}\u{43e}\u{432}\u{430}\u{43d}\u{44b}";
const CYRILLIC_THIRTEEN: &str =
    "\u{43f}\u{435}\u{440}\u{435}\u{438}\u{43c}\u{435}\u{43d}\u{43e}\u{432}\u{430}\u{442}\u{44c}";

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    Ok(sandbox)
}

fn ask(sandbox: &Sandbox, words: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut args = vec!["search", "--"];
    args.extend_from_slice(words);
    sandbox.kioku(&args).agent("ana").run()
}

/// The numbers of the memories a search finds, from the smallest.
fn found(sandbox: &Sandbox, words: &[&str]) -> Result<Vec<i64>, Box<dyn Error>> {
    let out = ask(sandbox, words)?;
    assert_eq!(out.code, 0, "{words:?}: {out:?}");
    let mut all = numbers(&out);
    all.sort_unstable();
    Ok(all)
}

fn first_line(out: &Out) -> &str {
    out.stdout.lines().next().unwrap_or_default()
}

// a word of more than seven letters is looked for by its first seven; one of seven or fewer is looked for whole.
#[test]
fn a_word_of_eight_letters_finds_the_word_of_seven_that_starts_it_and_not_the_reverse() -> TestResult
{
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Printer setup",
        "The office printer needs a driver.",
    )?;
    sandbox.save(
        "ana",
        "lesson",
        "Printers list",
        "Every printers entry is kept here.",
    )?;
    assert_eq!(found(&sandbox, &["printer"])?, [1]);
    assert_eq!(found(&sandbox, &["printers"])?, [1, 2]);
    assert_eq!(found(&sandbox, &["PRINTERS"])?, [1, 2]);
    assert_eq!(found(&sandbox, &["Printers"])?, [1, 2]);
    Ok(())
}

// the question about a word also finds the other forms of it.
#[test]
fn a_long_word_finds_the_other_forms_of_the_same_word() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Relocated crates",
        "The crates were relocated last week.",
    )?;
    sandbox.save(
        "ana",
        "lesson",
        "Relocation plan",
        "The relocation plan names every shelf.",
    )?;
    sandbox.save("ana", "lesson", "Coffee machine", "Descale it every month.")?;
    assert_eq!(found(&sandbox, &["relocating"])?, [1, 2]);
    assert_eq!(found(&sandbox, &["relocation"])?, [1, 2]);
    assert!(found(&sandbox, &["reloc"])?.is_empty());
    assert!(found(&sandbox, &["relocat"])?.is_empty());
    assert!(found(&sandbox, &["descaling"])?.is_empty());
    assert_eq!(found(&sandbox, &["descaled"])?, [3]);
    Ok(())
}

// the order does not change: the title weighs three times the body, and on a tie the newest goes first.
#[test]
fn the_order_of_a_cut_word_is_the_order_of_the_index() -> TestResult {
    let sandbox = ready()?;
    let filler = "filler ".repeat(120);
    sandbox.save(
        "ana",
        "lesson",
        "Notes",
        &format!("{filler}spooler {filler}"),
    )?;
    sandbox.save("ana", "lesson", "Spooler crossing", "Short body.")?;
    sandbox.save("ana", "lesson", "Twin note", "spooler body")?;
    sandbox.save("ana", "lesson", "Twin note", "spooler body")?;
    let out = ask(&sandbox, &["spoolers"])?;
    assert_eq!(numbers(&out), [2, 4, 3, 1], "{out:?}");
    Ok(())
}

#[test]
fn a_replaced_memory_comes_last_when_the_start_of_a_word_finds_it() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Twin note", "spooler body")?;
    sandbox.save("ana", "lesson", "Twin note", "spooler body")?;
    let replaced = sandbox
        .kioku(&[
            "supersede",
            "2",
            "--reason",
            "Reworded",
            "--",
            "Twin note again",
            "newer spooler body",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(replaced.code, 0, "{replaced:?}");
    let out = ask(&sandbox, &["spoolers"])?;
    let shown = numbers(&out);
    assert_eq!(shown.last(), Some(&2), "{out:?}");
    assert_eq!(shown.len(), 3, "{out:?}");
    assert!(shown.contains(&1) && shown.contains(&3), "{out:?}");
    Ok(())
}

// the first line says the words as they were typed, and so does the note of the ceilings.
#[test]
fn the_first_line_says_the_words_as_they_were_typed() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Relocated crates", "Moved last week.")?;
    let out = ask(&sandbox, &["spoolers"])?;
    assert_eq!(
        first_line(&out),
        "search for \"spoolers\" in drawer home; use --all to search every drawer",
        "{out:?}"
    );
    let two = ask(&sandbox, &["Relocating", "relocation", "printer"])?;
    assert_eq!(
        first_line(&two),
        "search for \"relocating\" or \"relocation\" or \"printer\" in drawer home; use --all to search every drawer",
        "{two:?}"
    );
    assert_eq!(numbers(&two), [1], "{two:?}");
    assert!(!two.stdout.contains("left out"), "{two:?}");
    assert!(!two.stdout.contains("relocat\"*"), "{two:?}");
    Ok(())
}

// a letter with a mark written as a second piece is one letter; the cut leaves the mark with its letter.
#[test]
fn a_mark_written_apart_is_not_a_letter_and_stays_with_its_letter() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "The cafeteria menu",
        "Lunch is served in the cafeteria.",
    )?;
    sandbox.save(
        "ana",
        "lesson",
        "Notes on the cafetex",
        "The cafetex is far from town.",
    )?;
    sandbox.save("ana", "lesson", "Odd word", "A cafeter is no word.")?;
    // ten letters and a mark: looked for by cafeter
    assert_eq!(found(&sandbox, &["cafe\u{301}terias"])?, [1, 3]);
    // seven letters and a mark, eight characters: looked for whole
    assert_eq!(found(&sandbox, &["cafe\u{301}ter"])?, [3]);
    // eight letters and a mark
    assert_eq!(found(&sandbox, &["cafe\u{301}teri"])?, [1, 3]);
    // the mark follows the seventh letter and goes with it
    assert_eq!(found(&sandbox, &["cafeter\u{301}ias"])?, [1, 3]);
    Ok(())
}

// digits and the letters of other alphabets count one each, and a language with no spaces is one long word.
#[test]
fn digits_and_letters_of_other_alphabets_count_one_each() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Ticket log", "Ticket 1234567 was closed.")?;
    sandbox.save(
        "ana",
        "lesson",
        "Ticket log two",
        "Ticket 12345678 stays open.",
    )?;
    sandbox.save("ana", "knowledge", "Database choice", CHINESE_BODY)?;
    sandbox.save("ana", "lesson", "Files", CYRILLIC_BODY)?;
    assert_eq!(found(&sandbox, &["1234567"])?, [1]);
    assert_eq!(found(&sandbox, &["12345678"])?, [1, 2]);
    assert!(found(&sandbox, &[CHINESE_SEVEN])?.is_empty());
    assert_eq!(found(&sandbox, &[CHINESE_NINE])?, [3]);
    assert_eq!(found(&sandbox, &[CYRILLIC_THIRTEEN])?, [4]);
    Ok(())
}

const SYNTAX: [&str; 30] = [
    "((",
    "'",
    "\"",
    "\"\"",
    "a AND",
    "AND",
    "OR",
    "NOT",
    "NEAR(",
    "NEAR(a b)",
    "*",
    "-relocating",
    "col:relocating",
    "title:relocating",
    "^relocating",
    "relocating*",
    "\"relocating",
    "\"relocating\"",
    "(relocating OR",
    "(relocating)",
    "a\"b",
    "{title}:x",
    "relocating;DROP TABLE memory",
    "relocating'",
    "\\",
    "%",
    "relocating\\",
    "NOT relocating",
    "relocating AND NOT relocated",
    "NEAR(relocating",
];

// what is typed is text and never the syntax of the index, also around a word that is cut.
#[test]
fn text_that_looks_like_index_syntax_is_only_text_around_a_long_word() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Moved boxes", "The boxes were relocated.")?;
    for raw in SYNTAX {
        let apart = ask(&sandbox, &[raw, "relocating"])?;
        let joined = ask(&sandbox, &[&format!("{raw} relocating")])?;
        let alone = ask(&sandbox, &[raw])?;
        for out in [&apart, &joined, &alone] {
            assert!(matches!(out.code, 0 | 2), "{raw:?}: {out:?}");
            let text = out.all().to_lowercase();
            assert!(
                !text.contains("fts5") && !text.contains("syntax"),
                "{raw:?}: {out:?}"
            );
            assert!(!text.contains("database error"), "{raw:?}: {out:?}");
            assert!(!text.contains("unterminated"), "{raw:?}: {out:?}");
        }
        assert_eq!(numbers(&apart), [1], "{raw:?}: {apart:?}");
        assert_eq!(numbers(&joined), [1], "{raw:?}: {joined:?}");
        // a group such as `NEAR(relocating` is a phrase of two words; only a word on its own finds by itself
        let groups = kioku_core::search::terms(&[(*raw).to_owned()]).words;
        if groups.iter().any(|group| group == "relocating") {
            assert_eq!(numbers(&alone), [1], "{raw:?}: {alone:?}");
        }
    }
    Ok(())
}

// a star that was typed does not make a start of a short word.
#[test]
fn a_star_typed_after_a_short_word_does_not_make_it_a_start() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Moved boxes", "The boxes were relocated.")?;
    assert!(found(&sandbox, &["reloc*"])?.is_empty());
    assert!(found(&sandbox, &["relo*", "reloc*"])?.is_empty());
    assert_eq!(found(&sandbox, &["relocating*"])?, [1]);
    Ok(())
}

// seven signs that the index does not read as letters, or marks with no letter, are no error.
#[test]
fn a_start_that_the_index_reads_as_nothing_finds_nothing_and_is_no_error() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Moved boxes", "The boxes were relocated.")?;
    let signs = format!("{}\u{915}", "\u{93f}".repeat(7));
    let marks = format!("{}a", "\u{301}".repeat(8));
    for word in [signs, marks] {
        let out = ask(&sandbox, &[&word])?;
        assert!(matches!(out.code, 0 | 2), "{word:?}: {out:?}");
        let text = out.all().to_lowercase();
        assert!(
            !text.contains("fts5") && !text.contains("syntax") && !text.contains("database error"),
            "{word:?}: {out:?}"
        );
        assert!(numbers(&out).is_empty(), "{word:?}: {out:?}");
    }
    Ok(())
}

// a word of a hundred letters is no cut and says nothing; one of a hundred and one is cut and says so; both are looked
// for by their first seven letters.
#[test]
fn a_word_of_a_hundred_letters_has_no_note_and_one_of_a_hundred_and_one_has() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Extreme case",
        "An extremely long word was typed.",
    )?;
    let hundred = format!("extreme{}", "x".repeat(93));
    let out = ask(&sandbox, &[&hundred])?;
    assert_eq!(numbers(&out), [1], "{out:?}");
    assert!(!out.stdout.contains("left out"), "{out:?}");
    let beyond = ask(&sandbox, &[&format!("{hundred}x")])?;
    assert_eq!(numbers(&beyond), [1], "{beyond:?}");
    assert!(beyond.stdout.contains("left out"), "{beyond:?}");
    assert!(beyond.stdout.contains("100 letters"), "{beyond:?}");
    let short = ask(&sandbox, &["extremely"])?;
    assert!(!short.stdout.contains("left out"), "{short:?}");
    Ok(())
}

// the ceiling counts the words that were typed, before they are cut: three words with the same start spend three of the
// thirty-two, and the thirty-third is left out.
#[test]
fn the_thirty_third_word_is_left_out_even_when_three_words_before_it_share_a_start() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Target words",
        "The report mentions targetwords once.",
    )?;
    sandbox.save(
        "ana",
        "lesson",
        "Last words",
        "The report mentions lastwords once.",
    )?;
    let mut typed = vec!["targetwordsx".to_owned(), "relocating".to_owned()];
    typed.push("relocated".to_owned());
    typed.extend((1..=29).map(|n| format!("fillerword{n}")));
    typed.push("lastwordsx".to_owned());
    assert_eq!(typed.len(), 33);
    let words: Vec<&str> = typed.iter().map(String::as_str).collect();
    let out = ask(&sandbox, &words)?;
    assert_eq!(numbers(&out), [1], "{out:?}");
    assert!(out.stdout.contains("left out"), "{out:?}");
    assert!(out.stdout.contains(" 32 words"), "{out:?}");
    let few: Vec<&str> = words.iter().copied().take(32).collect();
    let thirty_two = ask(&sandbox, &few)?;
    assert!(!thirty_two.stdout.contains("left out"), "{thirty_two:?}");
    Ok(())
}

// five memories come by default, and the line that counts the rest and the way to see them use the same expression.
#[test]
fn five_come_by_default_and_the_way_to_the_rest_counts_the_same_words() -> TestResult {
    let sandbox = ready()?;
    for n in 1..=7 {
        sandbox.save(
            "ana",
            "lesson",
            &format!("Shelf {n}"),
            &format!("The shelf was arranged {n}."),
        )?;
    }
    let out = ask(&sandbox, &["arranges"])?;
    assert_eq!(numbers(&out).len(), 5, "{out:?}");
    let last = out.stdout.lines().last().unwrap_or_default();
    assert!(last.starts_with("2 more"), "{out:?}");
    assert!(last.contains("--limit 7"), "{out:?}");
    let all = sandbox
        .kioku(&["search", "--limit", "7", "arranges"])
        .agent("ana")
        .run()?;
    assert_eq!(numbers(&all).len(), 7, "{all:?}");
    assert!(!all.stdout.contains(" more"), "{all:?}");
    Ok(())
}

// two words with the same start weigh as one word: a memory that has the start once is not worth two.
#[test]
fn two_words_with_the_same_start_weigh_once() -> TestResult {
    let sandbox = ready()?;
    let filler = "filler ".repeat(6);
    sandbox.save(
        "ana",
        "lesson",
        "Move log",
        &format!("The shelf was relocated. {filler}"),
    )?;
    sandbox.save("ana", "lesson", "Gamma log", "gammaxx")?;
    let out = ask(&sandbox, &["relocating", "relocation", "gammaxx"])?;
    assert_eq!(numbers(&out), [2, 1], "{out:?}");
    Ok(())
}
