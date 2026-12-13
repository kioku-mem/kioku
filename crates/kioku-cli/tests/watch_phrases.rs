//! The file of phrases of the house, `<house>/.kioku/watch/corrections`: what a phrase is, how it is compared, the limits
//! of the file, of a phrase and of the list, the whole words, the first 1500 letters of a message, and the quote that the
//! line carries (at most two, at most 100 letters, escaped, with the blanks made one).

#[path = "support/harness.rs"]
mod harness;
#[path = "support/watch.rs"]
mod watch;
#[path = "support/window.rs"]
mod window;

use std::os::unix::fs::PermissionsExt;
use watch::{START, both_say, owner, pairs, phrases, phrases_bytes, say};
use window::{Res, Window};

/// What a conversation with one message of the owner and one answer gives with the file `file`.
fn after(file: &str, message: &str) -> Res<Option<String>> {
    let win = Window::new()?;
    phrases(&win, file)?;
    both_say(&win, &[owner("hi"), say(), owner(message), say()])
}

fn speaks(file: &str, message: &str) -> Res<bool> {
    Ok(after(file, message)?.is_some())
}

// with no file, with an empty one and with one of only comments, the phrases do not exist and only the rule of fifteen
// messages is left; the file is not made by any command.
#[test]
fn without_phrases_only_the_fifteen_messages_remain() -> Res<()> {
    let win = Window::new()?;
    let kioku = win.sandbox.house().join(".kioku");
    assert!(!kioku.join("watch").exists());
    assert_eq!(
        both_say(
            &win,
            &[owner("hi"), say(), owner("do not rush ahead"), say()]
        )?,
        None
    );
    assert!(both_say(&win, &pairs(15, "chat"))?.is_some());
    assert!(
        !kioku.join("watch").exists(),
        "nothing makes the file or its folder"
    );
    for text in ["", "\n\n  \n", "# only\n# comments\n"] {
        phrases(&win, text)?;
        assert_eq!(
            both_say(
                &win,
                &[owner("hi"), say(), owner("do not rush ahead"), say()]
            )?,
            None,
            "{text:?}"
        );
        assert!(both_say(&win, &pairs(15, "chat"))?.is_some());
    }
    Ok(())
}

// a blank line and a line that begins with `#` are not phrases; the blanks at the sides go away; the ones inside, in a
// row, are one; a line break of Windows is a blank too.
#[test]
fn a_phrase_is_what_is_left_of_a_line() -> Res<()> {
    assert!(speaks("# do not rush\n\n   \nstop it\n", "please stop it")?);
    assert!(!speaks("# do not rush\n", "do not rush")?);
    assert!(!speaks("#stop it\n", "stop it")?);
    assert!(!speaks("   # stop it\n", "stop it")?);
    assert!(speaks("   stop it   \n", "please stop it")?);
    assert!(speaks("stop \t  it\r\n", "please stop it")?);
    assert!(speaks("stop it\r\nsecond\r\n", "second")?);
    assert!(speaks("stop      it\n", "stop \n\t it now")?);
    assert!(speaks("stop it", "stop it")?);
    Ok(())
}

// the comparison is in lowercase (the lowercase of Unicode) and does not touch accents, in the phrase and in the message,
// with the blanks of the message made one.
#[test]
fn the_comparison_is_in_lowercase_and_keeps_accents() -> Res<()> {
    assert!(speaks("do not rush\n", "DO NOT RUSH")?);
    assert!(speaks("DO NOT Rush\n", "do not rush")?);
    assert!(speaks("\u{e1}rbol roto\n", "el \u{c1}RBOL   roto")?);
    assert!(!speaks("arbol roto\n", "el \u{e1}rbol roto")?);
    assert!(!speaks("\u{e1}rbol roto\n", "el arbol roto")?);
    assert!(speaks("do not rush\n", "do\u{a0}not\u{2003}rush")?);
    assert!(speaks("\u{3a3}\u{3a3}\n", "x \u{3c3}\u{3c3} x")?);
    Ok(())
}

// a phrase has to fall in whole words: what is right before and right after is not a letter or a digit, or it is the edge
// of the text; a later place with whole words is found even when an earlier one is not.
#[test]
fn a_phrase_falls_in_whole_words() -> Res<()> {
    let file = "stop\n";
    for yes in [
        "stop",
        "stop.",
        "(stop)",
        "do stop now",
        "say \"stop\"",
        "stop_it",
        "a-stop-b",
        "nonstop, but stop",
        "stop\u{2014}go",
    ] {
        assert!(speaks(file, yes)?, "{yes}");
    }
    for no in [
        "stopping",
        "nonstop",
        "stop2",
        "2stop",
        "unstoppable",
        "\u{e9}stop",
        "stop\u{e9}",
        "stop\u{4e2d}",
    ] {
        assert!(!speaks(file, no)?, "{no}");
    }
    assert!(speaks("rush ahead\n", "do not rush ahead.")?);
    assert!(!speaks("rush ahead\n", "do not rush aheads")?);
    assert!(!speaks(
        "rush ahead\n",
        "do not rush aheadx, nor brush ahead"
    )?);
    Ok(())
}

// only the first 1500 letters of a message are looked at: a phrase that ends exactly there is found and one that is cut by
// it is not; the letters are the characters and not the bytes.
#[test]
fn only_the_first_1500_letters_are_read() -> Res<()> {
    let fill = |n: usize, tail: &str| format!("{} {tail}", "q".repeat(n));
    assert!(speaks("stop\n", &fill(1495, "stop"))?);
    assert!(!speaks("stop\n", &fill(1496, "stop"))?);
    assert!(!speaks("stop\n", &fill(1600, "stop"))?);
    let wide = |n: usize| format!("{} stop", "\u{e9}".repeat(n));
    assert!(speaks("stop\n", &wide(1495))?);
    assert!(!speaks("stop\n", &wide(1496))?);
    Ok(())
}

// a phrase of 80 letters is read, one of 81 is skipped, and the letters are characters and not bytes.
#[test]
fn a_phrase_of_eighty_letters_is_read_and_one_of_eighty_one_is_skipped() -> Res<()> {
    let eighty = format!("{}\n", "x".repeat(80));
    let long = format!("{}\n", "x".repeat(81));
    assert!(speaks(&eighty, eighty.trim())?);
    assert!(!speaks(&long, long.trim())?);
    let wide = "\u{e9}".repeat(80);
    assert!(speaks(&format!("{wide}\n"), &wide)?);
    let wider = "\u{e9}".repeat(81);
    assert!(!speaks(&format!("{wider}\n"), &wider)?);
    let after_long = format!("{long}stop\n");
    assert!(
        speaks(&after_long, "stop")?,
        "the line that is too long is skipped and the next one is read"
    );
    Ok(())
}

// the list stops at 200 phrases: the 200th is read and the 201st is not; what is skipped (comments, blanks, phrases that are
// too long) is not counted.
#[test]
fn the_list_stops_at_two_hundred_phrases() -> Res<()> {
    let fillers = |count: usize, between: &str| -> String {
        let parts: Vec<String> = (0..count)
            .map(|at| format!("filler{at}x\n{between}"))
            .collect();
        parts.concat()
    };
    let last_in = format!("{}stop in\nstop out\n", fillers(200, ""));
    assert!(!speaks(&last_in, "stop in")?, "the phrase 201 is not read");
    let file = format!("{}stop in\nstop out\n", fillers(199, ""));
    assert!(speaks(&file, "stop in")?, "the phrase 200 is read");
    assert!(!speaks(&file, "stop out")?);
    let skipped = format!("# comment\n\n{}\n", "z".repeat(90));
    let file = format!("{}stop in\nstop out\n", fillers(199, &skipped));
    assert!(
        speaks(&file, "stop in")?,
        "comments, blanks and long lines do not count"
    );
    assert!(!speaks(&file, "stop out")?);
    Ok(())
}

// the file may be 64 KiB: with exactly 65536 bytes it is read and with one more it is as if there were none.
#[test]
fn the_file_may_be_sixty_four_kib() -> Res<()> {
    let build = |size: usize| {
        let head = "stop in\n";
        let pad = "#".repeat(size.saturating_sub(head.len()));
        format!("{head}{pad}")
    };
    let exact = build(65_536);
    assert_eq!(exact.len(), 65_536);
    assert!(speaks(&exact, "stop in")?);
    let over = build(65_537);
    assert_eq!(over.len(), 65_537);
    assert!(!speaks(&over, "stop in")?);
    assert!(!speaks(&format!("{over}\n"), "stop in")?);
    Ok(())
}

// a file that is not UTF-8, that is a folder, that does not exist or cannot be read is a house with no phrases, and it is
// read in each call: a change is seen at once.
#[test]
fn a_file_that_cannot_be_used_is_a_house_with_no_phrases() -> Res<()> {
    let win = Window::new()?;
    let lines = [owner("hi"), say(), owner("do not rush ahead"), say()];
    phrases(&win, "do not rush ahead\n")?;
    assert!(both_say(&win, &lines)?.is_some());
    phrases_bytes(&win, b"do not rush ahead\n\xff\xfe\n")?;
    assert_eq!(both_say(&win, &lines)?, None);
    phrases(&win, "do not rush ahead\n")?;
    assert!(both_say(&win, &lines)?.is_some());
    let file = win
        .sandbox
        .house()
        .join(".kioku")
        .join("watch")
        .join("corrections");
    std::fs::remove_file(&file)?;
    assert_eq!(both_say(&win, &lines)?, None);
    std::fs::create_dir(&file)?;
    assert_eq!(both_say(&win, &lines)?, None);
    std::fs::remove_dir(&file)?;
    std::fs::write(&file, "do not rush ahead\n")?;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000))?;
    let readable = std::fs::read(&file).is_ok();
    if !readable {
        assert_eq!(both_say(&win, &lines)?, None);
    }
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644))?;
    assert!(both_say(&win, &lines)?.is_some());
    Ok(())
}

// a pipe with nobody on the other side in the place of the file is not opened (opening it would wait for ever): the watch
// goes on with no phrases and speaks by the rule of fifteen messages, well before the deadline.
#[test]
fn a_pipe_in_place_of_the_file_is_not_opened() -> Res<()> {
    let win = Window::new()?;
    let folder = win.sandbox.house().join(".kioku").join("watch");
    std::fs::create_dir_all(&folder)?;
    let pipe = folder.join("corrections");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()?
            .success()
    );
    let started = std::time::Instant::now();
    assert!(both_say(&win, &pairs(15, "chat"))?.is_some());
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
    Ok(())
}

fn quoted(text: &str) -> Vec<String> {
    let key = "correction: ";
    let from = text.find(key).map_or(0, |at| at.saturating_add(key.len()));
    let to = text.find(". A rule, a decision").unwrap_or(text.len());
    let part = text.get(from..to).unwrap_or_default();
    let mut found = Vec::new();
    let mut cite = String::new();
    let (mut inside, mut escaped) = (false, false);
    for c in part.chars() {
        if !inside {
            inside = c == '"';
            cite.clear();
        } else if escaped {
            cite.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            found.push(std::mem::take(&mut cite));
            inside = false;
        } else {
            cite.push(c);
        }
    }
    found
}

// the line quotes the owner: the message that matched, from at most 30 letters before the phrase and for at most 100
// letters, with the blanks in a row made one, between double quotes.
#[test]
fn a_quote_begins_before_the_phrase_and_is_cut_at_a_hundred_letters() -> Res<()> {
    let message = format!(
        "{} do   not\n rush ahead {}",
        "a".repeat(50),
        "b".repeat(200)
    );
    let text = after("do not rush ahead\n", &message)?.ok_or("no line")?;
    let cite = quoted(&text);
    let expected = format!("{} do not rush ahead {}", "a".repeat(29), "b".repeat(100));
    assert_eq!(
        cite,
        vec![expected.chars().take(100).collect::<String>()],
        "{text}"
    );
    let short = after("do not rush ahead\n", "Please,  do not   rush ahead")?.ok_or("no line")?;
    assert_eq!(
        quoted(&short),
        vec!["Please, do not rush ahead".to_owned()],
        "{short}"
    );
    let text = after("rush\n", &format!("{} rush", "c".repeat(29)))?.ok_or("no line")?;
    assert_eq!(
        quoted(&text),
        vec![format!("{} rush", "c".repeat(29))],
        "{text}"
    );
    let text = after("rush\n", &format!("{} rush", "c".repeat(31)))?.ok_or("no line")?;
    assert_eq!(
        quoted(&text),
        vec![format!("{} rush", "c".repeat(29))],
        "{text}"
    );
    Ok(())
}

// what a person wrote is data: the quote and the backslash go with a backslash, and every control character, the
// separators of line of Unicode and the characters from 0x80 to 0x9f go as `\u{<hex>}`.
#[test]
fn a_quote_is_escaped_like_a_file_name() -> Res<()> {
    let text = after(
        "stop\n",
        "say \"stop\" and \\ then\u{1b}[0m \u{7f} \u{9f}\u{0}",
    )?
    .ok_or("no line")?;
    assert!(
        text.contains("\"say \\\"stop\\\" and \\\\ then\\u{1b}[0m \\u{7f} \\u{9f}\\u{0}\""),
        "{text}"
    );
    assert!(!text.contains('\u{1b}') && !text.contains('\u{0}'));
    assert!(!text.contains('\n'), "{text}");
    Ok(())
}

// at most two quotes, from the most recent suspect messages, older first; a message that matches twice is quoted once.
#[test]
fn at_most_two_quotes_from_the_most_recent_suspects() -> Res<()> {
    let win = Window::new()?;
    phrases(&win, "not like that\n")?;
    let lines = [
        owner("oldest, not like that"),
        say(),
        owner("middle, not like that"),
        say(),
        owner("plain"),
        say(),
        owner("newest, not like that and not like that"),
        say(),
    ];
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(text.contains(" These may hold a correction: \"middle, not like that\"; \"newest, not like that and not like that\"."), "{text}");
    assert!(!text.contains("oldest"), "{text}");
    assert!(
        text.starts_with(&format!(
            "{START} 4 messages of the person and no write of yours in Kioku since this session began ("
        )) && text.contains(" UTC). These may hold"),
        "{text}"
    );
    let one = both_say(
        &win,
        &[owner("plain"), say(), owner("not like that"), say()],
    )?
    .ok_or("no line")?;
    assert!(
        one.contains("These may hold a correction: \"not like that\"."),
        "{one}"
    );
    Ok(())
}

// the whole context fits in what a hook can give: two quotes made only of characters that are written with ten units each
// stay far inside the 10000 units.
#[test]
fn the_context_fits_in_ten_thousand_units() -> Res<()> {
    let win = Window::new()?;
    phrases(&win, "stop\n")?;
    let wild = format!("stop{}", "\u{10ffff}".repeat(150));
    let heavy = format!("stop{}", "\u{1}".repeat(150));
    let lines = [
        owner(&heavy),
        say(),
        owner(&wild),
        say(),
        owner("stop"),
        say(),
    ];
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    let units: usize = text.chars().map(char::len_utf16).sum();
    assert!(units <= 10_000, "{units}");
    Ok(())
}
