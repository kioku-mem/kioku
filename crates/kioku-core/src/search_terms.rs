//! The groups of a search: what a person typed, taken apart so that it can never act as the syntax of the index.
//! A group is a word, or two or more words that only signs lie between (`3-dec`, `docs/notes.md`); a blank ends a
//! group.

use crate::render::needs_escape;
use crate::tokenizer::Tokenizer;

/// The most words one search looks for, counted in all its groups; the rest are left out.
pub const MAX_TERMS: usize = 32;
/// The most letters of one word; the rest of a longer word is left out.
pub const MAX_TERM_LETTERS: usize = 100;
/// How many letters of a word are looked for when the word is longer than this: the first ones, so that a question
/// about a word also finds its other forms ("relocating" finds "relocated" and "relocation"). A word of this many
/// letters or fewer is looked for whole. Combining marks are not letters. Seven was measured on a set of real
/// questions: five letters finds fewer of the right memories than whole words do, and the difference between six
/// and seven letters is one question, which is noise.
pub const PREFIX_LETTERS: usize = 7;

fn is_word_letter(c: char) -> bool {
    c.is_alphanumeric() || ('\u{300}'..='\u{36f}').contains(&c)
}

/// The groups to look for in what a person typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Terms {
    /// The groups, in the order they were typed, each as it was typed but in lower case: a word is a group of one.
    /// What lies between the words of a group is kept, so that the text can be typed again and says the same group.
    pub words: Vec<String>,
    /// Whether some word, or part of a word, was left out because of the limits.
    pub cut: bool,
}

/// A group while it is read: each word with the signs that stood before it.
type Parts = Vec<(String, String)>;

/// The runs of a text: `true` for a run of letters, digits and marks, `false` for a run of anything else.
fn runs(text: &str) -> Vec<(bool, &str)> {
    let marked: Vec<(usize, char)> = text.char_indices().collect();
    let mut found = Vec::new();
    for chunk in marked.chunk_by(|a, b| is_word_letter(a.1) == is_word_letter(b.1)) {
        if let (Some(&(start, first)), Some(&(at, last))) = (chunk.first(), chunk.last())
            && let Some(run) = text.get(start..at.saturating_add(last.len_utf8()))
        {
            found.push((is_word_letter(first), run));
        }
    }
    found
}

/// The signs between two words as they were typed, where a character that could act on a terminal is a hyphen.
fn plain(between: &str) -> String {
    between
        .chars()
        .map(|c| if needs_escape(c) { '-' } else { c })
        .collect()
}

/// The groups of one text, and whether a word of it was longer than the limit. A blank ends a group. A run of
/// marks without a letter or a digit is only a sign.
fn groups_of(text: &str, cut: &mut bool) -> Vec<Parts> {
    let mut groups: Vec<Parts> = Vec::new();
    let mut open: Parts = Vec::new();
    let mut between = String::new();
    for (is_word, run) in runs(text) {
        if is_word && run.chars().any(char::is_alphanumeric) {
            *cut |= run.chars().nth(MAX_TERM_LETTERS).is_some();
            let word: String = run
                .chars()
                .take(MAX_TERM_LETTERS)
                .collect::<String>()
                .to_lowercase();
            let signs = if open.is_empty() {
                String::new()
            } else {
                plain(&between)
            };
            open.push((signs, word));
            between.clear();
        } else if run.chars().any(char::is_whitespace) {
            if !open.is_empty() {
                groups.push(std::mem::take(&mut open));
            }
            between.clear();
        } else {
            between.push_str(run);
        }
    }
    if !open.is_empty() {
        groups.push(open);
    }
    groups
}

/// What tells two groups apart: their words.
fn key_of(parts: &Parts) -> String {
    parts
        .iter()
        .map(|(_, word)| word.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The group written as it was typed.
fn written(parts: &Parts) -> String {
    let mut text = String::new();
    for (signs, word) in parts {
        text.push_str(signs);
        text.push_str(word);
    }
    text
}

/// The groups to look for in what a person typed. A word is a run of letters and digits; a group is two or more
/// words that only signs lie between, and a blank ends it. Everything that is not a letter, a digit or a blank
/// separates words, so the text can never act as the syntax of the index. A group that repeats is left out. The
/// limit of words counts the words of every group; a group that does not fit is cut to the words that do.
#[must_use]
pub fn terms(typed: &[String]) -> Terms {
    let mut found = Terms {
        words: Vec::new(),
        cut: false,
    };
    let mut keys: Vec<String> = Vec::new();
    let mut count = 0_usize;
    for text in typed {
        for mut parts in groups_of(text, &mut found.cut) {
            if keys.contains(&key_of(&parts)) {
                continue;
            }
            let room = MAX_TERMS.saturating_sub(count);
            if room == 0 {
                found.cut = true;
                continue;
            }
            if parts.len() > room {
                found.cut = true;
                parts.truncate(room);
                if keys.contains(&key_of(&parts)) {
                    continue;
                }
            }
            count = count.saturating_add(parts.len());
            keys.push(key_of(&parts));
            found.words.push(written(&parts));
        }
    }
    found
}

/// Whether a group is a single word with no sign: what can be typed on a command line as it is.
pub(crate) fn is_plain_word(group: &str) -> bool {
    !group.is_empty() && group.chars().all(is_word_letter)
}

/// The words of a group, as `terms` found them.
fn words_of(group: &str) -> Vec<&str> {
    group
        .split(|c| !is_word_letter(c))
        .filter(|piece| piece.chars().any(char::is_alphanumeric))
        .collect()
}

fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// The piece of the expression for one word: the word in quotes when it has `PREFIX_LETTERS` letters or fewer, and
/// its first `PREFIX_LETTERS` letters in quotes followed by a star when it has more. Combining marks are not
/// letters: the cut falls after the last letter and the marks that follow it, never between a letter and its mark.
fn piece(word: &str) -> String {
    let mut letters = 0_usize;
    let cut = word.char_indices().find(|&(_, c)| {
        if is_mark(c) {
            return false;
        }
        letters = letters.saturating_add(1);
        letters > PREFIX_LETTERS
    });
    match cut.and_then(|(at, _)| word.get(..at)) {
        Some(start) => format!("\"{start}\"*"),
        None => format!("\"{word}\""),
    }
}

/// The expression the index understands for these groups. With the splitter of words, a group is its words as a phrase
/// (the pieces joined with `+`: the words one after the other, in that order) and the groups are joined with OR. With
/// the splitter of three letters every word of every group is a piece of its own, joined with OR, as a word always
/// was. A word is a quoted piece, a long word only by its first letters, and each word of a phrase has its own star,
/// so the cut falls on every word of a group. A piece that an earlier one already gave is left out, so two words with
/// the same start weigh as one. The words hold only letters, digits and marks, so nothing in them can be taken for
/// syntax; the only star is the one written here after the closing quote.
pub(crate) fn expression(groups: &[String], tokenizer: Tokenizer) -> String {
    let mut pieces: Vec<String> = Vec::new();
    for group in groups {
        let words = words_of(group);
        let next: Vec<String> = match tokenizer {
            Tokenizer::Unicode61 => vec![
                words
                    .iter()
                    .map(|word| piece(word))
                    .collect::<Vec<_>>()
                    .join(" + "),
            ],
            Tokenizer::Trigram => words.iter().map(|word| piece(word)).collect(),
        };
        for one in next {
            if !one.is_empty() && !pieces.contains(&one) {
                pieces.push(one);
            }
        }
    }
    pieces.join(" OR ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(typed: &[&str]) -> Vec<String> {
        terms(
            &typed
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>(),
        )
        .words
    }

    #[test]
    fn a_word_is_a_run_of_letters_and_digits() {
        assert_eq!(words(&["printer", "Setup"]), ["printer", "setup"]);
        assert_eq!(words(&["col:printer", "-a_b"]), ["col:printer", "a_b"]);
        assert_eq!(
            words(&["col printer", "a", "b"]),
            ["col", "printer", "a", "b"]
        );
        assert_eq!(
            words(&["camion", "d\u{e9}j\u{e0}"]),
            ["camion", "d\u{e9}j\u{e0}"]
        );
    }

    #[test]
    fn syntax_and_signs_are_never_words() {
        for typed in [
            "((", "'", "\"", "*", "^", "-", "", "  ", "\u{1b}", "..", "\\", "%",
        ] {
            assert!(words(&[typed]).is_empty(), "{typed:?}");
        }
        assert_eq!(words(&["NEAR(a b)"]), ["near(a", "b"]);
        assert_eq!(words(&["a\"b"]), ["a\"b"]);
    }

    #[test]
    fn repeated_words_count_once_and_there_is_a_ceiling() {
        assert_eq!(words(&["Cat", "cat", "CAT dog"]), ["cat", "dog"]);
        let many: Vec<String> = (0..100).map(|n| format!("w{n}")).collect();
        let limited = terms(&many);
        assert_eq!(limited.words.len(), MAX_TERMS);
        assert!(limited.cut);
        let long = "x".repeat(500);
        assert_eq!(words(&[&long])[0].chars().count(), MAX_TERM_LETTERS);
        assert!(terms(&[long]).cut);
        assert!(!terms(&["short words only".to_owned()]).cut);
    }

    #[test]
    fn the_expression_quotes_every_word_and_joins_them_with_or() {
        let both = words(&["printer", "setup"]);
        assert_eq!(
            expression(&both, Tokenizer::Unicode61),
            "\"printer\" OR \"setup\""
        );
    }

    fn expression_of(typed: &[&str]) -> String {
        expression(&words(typed), Tokenizer::Unicode61)
    }

    fn piece_of(word: &str) -> String {
        expression(&[word.to_owned()], Tokenizer::Unicode61)
    }

    #[test]
    fn a_group_is_a_phrase_with_the_cut_on_each_of_its_words() {
        assert_eq!(expression_of(&["3-dec"]), "\"3\" + \"dec\"");
        assert_eq!(expression_of(&["2031-02-07"]), "\"2031\" + \"02\" + \"07\"");
        assert_eq!(
            expression_of(&["relocating-printers/queue"]),
            "\"relocat\"* + \"printer\"* + \"queue\""
        );
        assert_eq!(
            expression_of(&["3-dec log house-0abc"]),
            "\"3\" + \"dec\" OR \"log\" OR \"house\" + \"0abc\""
        );
        assert_eq!(
            expression_of(&["3-dec", "3/dec", "3_dec"]),
            "\"3\" + \"dec\""
        );
        assert_eq!(expression_of(&["3 dec"]), "\"3\" OR \"dec\"");
    }

    #[test]
    fn with_trigrams_every_word_of_a_group_is_a_piece_of_its_own() {
        let typed = words(&["3-dec relocating-printers log dec"]);
        assert_eq!(
            expression(&typed, Tokenizer::Trigram),
            "\"3\" OR \"dec\" OR \"relocat\"* OR \"printer\"* OR \"log\""
        );
        assert_eq!(
            expression(&words(&["printer"]), Tokenizer::Trigram),
            expression(&words(&["printer"]), Tokenizer::Unicode61)
        );
    }

    #[test]
    fn a_group_is_the_words_between_signs_and_a_blank_ends_it() {
        assert_eq!(
            words(&["3-dec", "Docs/Notes.md  and\tmore", "a - b", "x\u{1b}y"]),
            ["3-dec", "docs/notes.md", "and", "more", "a", "b", "x-y"]
        );
        assert_eq!(words(&["--3-dec--"]), ["3-dec"]);
        assert_eq!(words(&["a-\u{301}-b"]), ["a-\u{301}-b"]);
        assert_eq!(words(&["a\u{301}b"]), ["a\u{301}b"]);
    }

    #[test]
    fn a_group_that_repeats_is_left_out_whatever_its_signs() {
        assert_eq!(
            words(&["3-dec", "3/dec", "3-DEC 3 dec"]),
            ["3-dec", "3", "dec"]
        );
        assert!(!terms(&["3-dec 3/dec".to_owned()]).cut);
    }

    #[test]
    fn the_ceiling_counts_the_words_of_every_group_and_cuts_the_group_that_does_not_fit() {
        let many: Vec<String> = (0..30).map(|n| format!("w{n}")).collect();
        let mut typed = many.clone();
        typed.push("a-b-c".to_owned());
        let found = terms(&typed);
        assert_eq!(found.words.len(), 31);
        assert_eq!(found.words.last().map(String::as_str), Some("a-b"));
        assert!(found.cut);
        typed.push("d".to_owned());
        assert_eq!(terms(&typed).words.len(), 31);
        let exact = terms(&[many.join(" "), "a-b".to_owned()]);
        assert_eq!(exact.words.len(), 31);
        assert!(!exact.cut);
        let long_group = (0..40)
            .map(|n| format!("n{n}"))
            .collect::<Vec<_>>()
            .join("-");
        let cut = terms(&[long_group]);
        assert_eq!(cut.words.len(), 1);
        assert_eq!(
            cut.words.first().map(|group| group.split('-').count()),
            Some(MAX_TERMS)
        );
        assert!(cut.cut);
    }

    #[test]
    fn a_word_longer_than_the_limit_inside_a_group_is_cut_and_said() {
        let long = "x".repeat(MAX_TERM_LETTERS + 1);
        let found = terms(&[format!("a-{long}")]);
        assert!(found.cut);
        assert_eq!(found.words, [format!("a-{}", "x".repeat(MAX_TERM_LETTERS))]);
    }

    #[test]
    fn only_a_word_without_signs_can_be_typed_as_it_is() {
        assert!(is_plain_word("printer"));
        assert!(is_plain_word("cafe\u{301}"));
        assert!(!is_plain_word("3-dec"));
        assert!(!is_plain_word(""));
        assert!(!is_plain_word("a b"));
    }

    #[test]
    fn the_cut_is_one_constant_and_a_word_of_that_many_letters_stays_whole() {
        assert_eq!(PREFIX_LETTERS, 7);
        let whole = "a".repeat(PREFIX_LETTERS);
        assert_eq!(piece_of(&whole), format!("\"{whole}\""));
        let longer = format!("{whole}a");
        assert_eq!(piece_of(&longer), format!("\"{whole}\"*"));
    }

    #[test]
    fn the_table_of_letters_and_marks_gives_each_piece() {
        let chinese = "\u{51b3}\u{5b9a}\u{4f7f}\u{7528}\u{6570}\u{636e}\u{5e93}\u{6765}\u{4fdd}";
        let chinese_start = "\u{51b3}\u{5b9a}\u{4f7f}\u{7528}\u{6570}\u{636e}\u{5e93}";
        let cyrillic = "\u{43f}\u{435}\u{440}\u{435}\u{438}\u{43c}\u{435}\u{43d}\u{43e}\u{432}\u{430}\u{442}\u{44c}";
        let cyrillic_start = "\u{43f}\u{435}\u{440}\u{435}\u{438}\u{43c}\u{435}";
        let rows: Vec<(String, String)> = vec![
            ("printer".to_owned(), "\"printer\"".to_owned()),
            ("printers".to_owned(), "\"printer\"*".to_owned()),
            ("cafe\u{301}ter".to_owned(), "\"cafe\u{301}ter\"".to_owned()),
            (
                "cafe\u{301}terias".to_owned(),
                "\"cafe\u{301}ter\"*".to_owned(),
            ),
            (
                "cafeter\u{301}ias".to_owned(),
                "\"cafeter\u{301}\"*".to_owned(),
            ),
            ("12345678".to_owned(), "\"1234567\"*".to_owned()),
            (chinese.to_owned(), format!("\"{chinese_start}\"*")),
            (cyrillic.to_owned(), format!("\"{cyrillic_start}\"*")),
            ("\u{301}abcdefg".to_owned(), "\"\u{301}abcdefg\"".to_owned()),
            (
                "\u{301}abcdefgh".to_owned(),
                "\"\u{301}abcdefg\"*".to_owned(),
            ),
            (
                "abcdefg\u{301}\u{302}".to_owned(),
                "\"abcdefg\u{301}\u{302}\"".to_owned(),
            ),
            (
                "abcdefg\u{301}\u{302}h".to_owned(),
                "\"abcdefg\u{301}\u{302}\"*".to_owned(),
            ),
        ];
        for (word, piece) in rows {
            assert_eq!(piece_of(&word), piece, "{word:?}");
        }
    }

    #[test]
    fn the_cut_never_falls_between_a_letter_and_its_mark_or_inside_a_character() {
        for letter in ['a', '\u{f1}', '\u{43f}', '\u{51b3}', '\u{20000}'] {
            for marks in ["", "\u{301}", "\u{301}\u{302}"] {
                let unit = format!("{letter}{marks}");
                let start = unit.repeat(PREFIX_LETTERS);
                assert_eq!(
                    piece_of(&unit.repeat(10)),
                    format!("\"{start}\"*"),
                    "{unit:?}"
                );
                assert_eq!(piece_of(&start), format!("\"{start}\""), "{unit:?}");
            }
        }
    }

    #[test]
    fn the_expression_has_one_piece_for_each_start_in_the_order_typed() {
        assert_eq!(
            expression_of(&["printers relocating setup relocation relocat printer"]),
            "\"printer\"* OR \"relocat\"* OR \"setup\" OR \"relocat\" OR \"printer\""
        );
        assert_eq!(
            expression_of(&["Relocating", "RELOCATION", "relocated"]),
            "\"relocat\"*"
        );
        assert_eq!(expression_of(&["reloc*"]), "\"reloc\"");
        assert_eq!(expression_of(&["relocating*"]), "\"relocat\"*");
    }

    fn is_well_formed(expression: &str) -> bool {
        expression
            .split(" OR ")
            .flat_map(|phrase| phrase.split(" + "))
            .all(|piece| {
                let Some(rest) = piece.strip_prefix('"') else {
                    return false;
                };
                let inner = rest.strip_suffix("\"*").or_else(|| rest.strip_suffix('"'));
                inner.is_some_and(|inner| !inner.is_empty() && inner.chars().all(is_word_letter))
            })
    }

    #[test]
    fn every_piece_is_letters_in_quotes_and_at_most_one_star_after_them() {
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
            for typed in [
                format!("{raw} relocating"),
                format!("relocating {raw}"),
                format!("\"relocating\" {raw} printers*"),
            ] {
                let expression = expression_of(&[&typed]);
                assert!(is_well_formed(&expression), "{typed:?}: {expression}");
                assert!(expression.contains("\"relocat\"*"), "{typed:?}");
            }
            for glued in [format!("{raw}relocating"), format!("relocating{raw}")] {
                let expression = expression_of(&[&glued]);
                assert!(is_well_formed(&expression), "{glued:?}: {expression}");
            }
        }
        assert!(is_well_formed("\"relocat\"* OR \"setup\""));
        assert!(!is_well_formed("\"relocat*\""));
        assert!(!is_well_formed("relocat*"));
        assert!(!is_well_formed("\"\"*"));
    }

    #[test]
    fn the_ceilings_count_the_words_typed_before_any_word_is_cut() {
        let mut typed: Vec<String> = ["relocating", "relocation", "relocated"]
            .iter()
            .map(|word| (*word).to_owned())
            .collect();
        typed.extend((0..30).map(|n| format!("w{n}")));
        let found = terms(&typed);
        assert_eq!(found.words.len(), MAX_TERMS);
        assert!(found.cut);
        let joined = expression(&found.words, Tokenizer::Unicode61);
        assert!(joined.contains("\"w28\""), "{joined}");
        assert!(!joined.contains("\"w29\""), "{joined}");
        assert_eq!(joined.matches("\"relocat\"*").count(), 1);
        let hundred = "x".repeat(MAX_TERM_LETTERS);
        let at_the_limit = terms(std::slice::from_ref(&hundred));
        assert!(!at_the_limit.cut);
        assert_eq!(expression_of(&[&hundred]), "\"xxxxxxx\"*");
        let beyond = terms(&[format!("{hundred}x")]);
        assert!(beyond.cut);
        assert_eq!(
            expression(&beyond.words, Tokenizer::Unicode61),
            "\"xxxxxxx\"*"
        );
        assert!(!terms(&["relocating".to_owned()]).cut);
    }
}
