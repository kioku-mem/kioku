//! Searching by words: what is found, in which order, and how the answer looks.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, fixture, numbers};
use std::error::Error;

fn ready() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    Ok(sandbox)
}

fn date_of(sandbox: &Sandbox, number: i64) -> Result<String, Box<dyn Error>> {
    let created: String = sandbox.raw()?.query_row(
        "SELECT created_at FROM memory WHERE id = ?1",
        [number],
        |row| row.get(0),
    )?;
    Ok(created.chars().take(10).collect())
}

// the whole answer is fixed text: where it searched, then each memory with its kind, whose it is, its date and
// its title, and the start of its body quoted underneath. Whose it is says `yours` to the one who reads.
#[test]
fn the_answer_says_where_it_searched_and_whose_each_memory_is() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Printer setup",
        "The printer needs a driver.",
    )?;
    sandbox.save(
        "bo",
        "decision",
        "Budget notes",
        "Buy one printer.\nSecond line.",
    )?;
    let day = date_of(&sandbox, 1)?;
    let out = sandbox.kioku(&["search", "printer"]).agent("ana").run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(out.stderr, "");
    let expected = format!(
        "search for \"printer\" in the whole house, drawer home weighted\n\
         #1 | lesson | yours | {day} | drawer home | Printer setup\n\
         > The printer needs a driver.\n\
         #2 | decision | bo | {day} | drawer home | Budget notes\n\
         > Buy one printer.\n\
         > Second line.\n"
    );
    assert_eq!(out.stdout, expected, "{out:?}");
    let other = sandbox.kioku(&["search", "printer"]).agent("bo").run()?;
    assert!(other.stdout.contains("| ana |"), "{other:?}");
    assert!(other.stdout.contains("| yours |"), "{other:?}");
    Ok(())
}

// the words are joined with OR, capitals do not matter, and neither do accents with the default splitter.
#[test]
fn the_words_are_joined_with_or_and_capitals_and_accents_do_not_matter() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Printer setup",
        "The office printer needs the vendor driver.",
    )?;
    sandbox.save(
        "ana",
        "decision",
        "Other note",
        &fixture("accent_body.txt")?,
    )?;
    sandbox.save(
        "ana",
        "knowledge",
        "Coffee machine",
        "Descale it every month.",
    )?;
    let found = |words: &[&str]| -> Result<Vec<i64>, Box<dyn Error>> {
        let mut args = vec!["search", "--"];
        args.extend_from_slice(words);
        Ok(numbers(&sandbox.kioku(&args).agent("ana").run()?))
    };
    assert_eq!(found(&["printer"])?, [1]);
    assert_eq!(found(&["printer", "zzzunknownword"])?, [1]);
    assert_eq!(found(&["PRINTER"])?, [1]);
    assert_eq!(found(&["printer", "coffee"])?.len(), 2);
    assert_eq!(found(&["camion"])?, [2]);
    assert_eq!(found(&[&fixture("accent_query_marked.txt")?])?, [2]);
    assert_eq!(found(&[&fixture("accent_query_upper.txt")?])?, [2]);
    let spaced = sandbox
        .kioku(&["search", "printer coffee"])
        .agent("ana")
        .run()?;
    assert_eq!(numbers(&spaced).len(), 2, "{spaced:?}");
    Ok(())
}

// what is typed is text and never the syntax of the index.
#[test]
fn text_that_looks_like_index_syntax_is_only_text() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Printer setup",
        "The printer needs a driver. Use col and near, not far.",
    )?;
    for raw in [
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
        "-printer",
        "col:printer",
        "title:printer",
        "^printer",
        "printer*",
        "\"printer",
        "(printer OR",
        "a\"b",
        "{title}:x",
        "printer;DROP TABLE memory",
        "x'y",
        "\\",
        "%",
        "_",
        "..",
        "--",
        "\u{1b}[31m",
    ] {
        let out = sandbox.kioku(&["search", "--", raw]).agent("ana").run()?;
        assert!(matches!(out.code, 0 | 2), "{raw:?}: {out:?}");
        let text = out.all().to_lowercase();
        assert!(
            !text.contains("fts5") && !text.contains("syntax"),
            "{raw:?}: {out:?}"
        );
        assert!(!text.contains("database error"), "{raw:?}: {out:?}");
    }
    // `col:printer` is a group of two words, looked for as a phrase, so it is not the same as `printer`
    let group = sandbox
        .kioku(&["search", "--", "col:printer"])
        .agent("ana")
        .run()?;
    assert_eq!(group.code, 0, "{group:?}");
    assert!(group.stdout.contains("nothing found"), "{group:?}");
    for same in [
        "-printer",
        "^printer",
        "printer*",
        "\"printer",
        "(printer",
        "printer;",
    ] {
        let out = sandbox.kioku(&["search", "--", same]).agent("ana").run()?;
        assert_eq!(numbers(&out), [1], "{same:?}: {out:?}");
    }
    let operator = sandbox
        .kioku(&["search", "--", "NEAR(printer driver"])
        .agent("ana")
        .run()?;
    assert_eq!(numbers(&operator), [1], "{operator:?}");
    let word = sandbox.kioku(&["search", "--", "and"]).agent("ana").run()?;
    assert_eq!(word.code, 0, "{word:?}");
    Ok(())
}

#[test]
fn a_search_without_a_word_to_look_for_exits_2_and_says_what_to_write() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Printer", "Body")?;
    let none: [&[&str]; 4] = [
        &["search"],
        &["search", ""],
        &["search", "--", "(("],
        &["search", "  ", "*"],
    ];
    for args in none {
        let out = sandbox.kioku(args).agent("ana").run()?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert!(out.stderr.contains("kioku search"), "{out:?}");
        assert!(numbers(&out).is_empty());
    }
    Ok(())
}

// a search uses a limited number of words, and says so when it leaves some out.
#[test]
fn a_search_with_too_many_words_says_that_it_left_some_out() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Printer", "Body")?;
    let many: Vec<String> = (1..=40).map(|n| format!("word{n}")).collect();
    let mut args = vec!["search", "--"];
    args.extend(many.iter().map(String::as_str));
    let out = sandbox.kioku(&args).agent("ana").run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("left out"), "{out:?}");
    let few = sandbox.kioku(&["search", "printer"]).agent("ana").run()?;
    assert!(!few.stdout.contains("left out"), "{few:?}");
    Ok(())
}

#[test]
fn nothing_found_exits_0_and_gives_the_way_on() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Printer", "Body")?;
    let out = sandbox.kioku(&["search", "qqqzzzwww"]).agent("ana").run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("nothing found"), "{out:?}");
    assert!(out.stdout.contains("other words"), "{out:?}");
    let all = sandbox
        .kioku(&["search", "--all", "qqqzzzwww"])
        .agent("ana")
        .run()?;
    assert_eq!(all.code, 0, "{all:?}");
    assert!(all.stdout.contains("nothing found"), "{all:?}");
    Ok(())
}

// five by default, one line at the end with how many more and how to see them.
#[test]
fn five_come_by_default_and_one_line_counts_the_rest() -> TestResult {
    let sandbox = ready()?;
    for n in 1..=8 {
        sandbox.save(
            "ana",
            "lesson",
            &format!("Alpha note {n}"),
            &format!("Body about alpha number {n}"),
        )?;
    }
    let out = sandbox.kioku(&["search", "alpha"]).agent("ana").run()?;
    assert_eq!(numbers(&out).len(), 5, "{out:?}");
    let last = out.stdout.lines().last().unwrap_or_default();
    assert!(last.starts_with("3 more"), "{out:?}");
    assert!(last.contains("--limit 8"), "{out:?}");
    assert_eq!(out.stdout.matches("more").count(), 1, "{out:?}");
    let wider = sandbox
        .kioku(&["search", "--limit", "8", "alpha"])
        .agent("ana")
        .run()?;
    assert_eq!(numbers(&wider).len(), 8, "{wider:?}");
    assert!(!wider.stdout.contains("more"), "{wider:?}");
    let narrow = sandbox
        .kioku(&["search", "--limit", "2", "alpha"])
        .agent("ana")
        .run()?;
    assert_eq!(numbers(&narrow).len(), 2, "{narrow:?}");
    assert!(narrow.stdout.contains("6 more"), "{narrow:?}");
    for bad in ["0", "-1", "many", "", "1001"] {
        let out = sandbox
            .kioku(&["search", "--limit", bad, "alpha"])
            .agent("ana")
            .run()?;
        assert_eq!(out.code, 2, "{bad:?}: {out:?}");
        assert!(out.stderr.contains("--limit"), "{out:?}");
    }
    Ok(())
}

// current memories first; then the best match, with the title weighing three times the body; then the newest.
#[test]
fn the_title_weighs_more_and_the_newest_goes_first_on_a_tie() -> TestResult {
    let sandbox = ready()?;
    let filler = "filler ".repeat(120);
    sandbox.save(
        "ana",
        "lesson",
        "A long text",
        &format!("{filler}zebra {filler}"),
    )?;
    sandbox.save("ana", "lesson", "Zebra crossing", "Short body.")?;
    sandbox.save("ana", "lesson", "Twin note", "omega body")?;
    sandbox.save("ana", "lesson", "Twin note", "omega body")?;
    let zebra = sandbox.kioku(&["search", "zebra"]).agent("ana").run()?;
    assert_eq!(numbers(&zebra), [2, 1], "{zebra:?}");
    let omega = sandbox.kioku(&["search", "omega"]).agent("ana").run()?;
    assert_eq!(numbers(&omega), [4, 3], "{omega:?}");
    Ok(())
}

// the current memories come first, then the archived ones when they are asked for, then the replaced ones; the ones that
// do not count are marked and have no body.
#[test]
fn the_current_memories_go_first_and_the_others_are_marked() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Zebra zebra", "Old body about the zebra.")?;
    sandbox.save(
        "ana",
        "lesson",
        "Plain note",
        "A body that mentions zebra once.",
    )?;
    sandbox.save(
        "ana",
        "lesson",
        "Zebra again",
        "Another old body about zebra.",
    )?;
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER memory_keep")?;
    raw.execute_batch("UPDATE memory SET state = 'archived' WHERE id = 1")?;
    raw.execute_batch("UPDATE memory SET state = 'superseded' WHERE id = 3")?;
    let daily = sandbox.kioku(&["search", "zebra"]).agent("ana").run()?;
    assert_eq!(numbers(&daily), [2, 3], "{daily:?}");
    let out = sandbox
        .kioku(&["search", "--archived", "zebra"])
        .agent("ana")
        .run()?;
    assert_eq!(numbers(&out), [2, 1, 3], "{out:?}");
    assert!(out.stdout.contains("| archived | Zebra zebra"), "{out:?}");
    assert!(out.stdout.contains("| superseded | Zebra again"), "{out:?}");
    assert!(!out.stdout.contains("Old body"), "{out:?}");
    assert!(!out.stdout.contains("Another old body"), "{out:?}");
    assert!(out.stdout.contains("kioku show 1"), "{out:?}");
    assert!(
        out.stdout.contains("A body that mentions zebra once."),
        "{out:?}"
    );
    Ok(())
}

// a long body is cut or comes as its title, and the way to read it is given; a body of many short lines comes whole.
#[test]
fn a_long_body_is_cut_and_the_way_to_read_it_is_given() -> TestResult {
    let sandbox = ready()?;
    let long = "delta sentence number N of a very long body. ".repeat(200);
    sandbox.save("ana", "lesson", "A long memory", &long)?;
    let lines = (1..=30)
        .map(|n| format!("line {n} delta"))
        .collect::<Vec<_>>()
        .join("\n");
    sandbox.save("ana", "lesson", "Many lines", &lines)?;
    let out = sandbox.kioku(&["search", "delta"]).agent("ana").run()?;
    assert_eq!(numbers(&out).len(), 2, "{out:?}");
    assert!(
        out.stdout.contains("kioku show 1") || out.stdout.contains("kioku show <number>"),
        "{out:?}"
    );
    assert!(!out.stdout.contains("kioku show 2"), "{out:?}");
    assert!(
        out.stdout.len() < 4_000,
        "{} letters: {out:?}",
        out.stdout.len()
    );
    assert!(out.stdout.contains("> line 30 delta"), "{out:?}");
    let shown = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert!(shown.stdout.len() > 5_000, "show must keep the whole body");
    Ok(())
}

#[test]
fn a_short_body_comes_whole_and_has_no_way_to_read_more() -> TestResult {
    let sandbox = ready()?;
    sandbox.save("ana", "lesson", "Short", "Only two\nlines of delta")?;
    let out = sandbox.kioku(&["search", "delta"]).agent("ana").run()?;
    assert!(
        out.stdout.contains("> Only two\n> lines of delta\n"),
        "{out:?}"
    );
    assert!(!out.stdout.contains("kioku show"), "{out:?}");
    Ok(())
}

// what a person wrote is shown as data: quoted, with the control characters escaped, so it never looks like
// another line of the answer.
#[test]
fn what_people_wrote_cannot_look_like_another_result() -> TestResult {
    let sandbox = ready()?;
    sandbox.save(
        "ana",
        "lesson",
        "Title\n#99 | fake | yours | x | y",
        "#98 fake line\n#97 \u{1b}[31mred delta",
    )?;
    let out = sandbox.kioku(&["search", "delta"]).agent("ana").run()?;
    assert_eq!(numbers(&out), [1], "{out:?}");
    assert!(out.stdout.contains("Title\\n#99"), "{out:?}");
    assert!(out.stdout.contains("> #98 fake line\n"), "{out:?}");
    assert!(!out.stdout.contains('\u{1b}'), "{out:?}");
    Ok(())
}
