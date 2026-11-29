//! The words of a search: what a person typed, taken apart so that it can never act as the syntax of the index.

/// The most distinct words one search looks for; the rest are left out.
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

/// The words to look for in what a person typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Terms {
    /// The words, in the order they were typed.
    pub words: Vec<String>,
    /// Whether some word, or part of a word, was left out because of the limits.
    pub cut: bool,
}

/// The words to look for in what a person typed. A word is a run of letters and digits; everything else
/// separates words, so the text can never act as the syntax of the index. A word that repeats is left out.
#[must_use]
pub fn terms(typed: &[String]) -> Terms {
    let mut words: Vec<String> = Vec::new();
    let mut cut = false;
    for text in typed {
        for piece in text.split(|c| !is_word_letter(c)) {
            if !piece.chars().any(char::is_alphanumeric) {
                continue;
            }
            cut |= piece.chars().nth(MAX_TERM_LETTERS).is_some();
            let word: String = piece
                .chars()
                .take(MAX_TERM_LETTERS)
                .collect::<String>()
                .to_lowercase();
            if words.contains(&word) {
                continue;
            }
            if words.len() < MAX_TERMS {
                words.push(word);
            } else {
                cut = true;
            }
        }
    }
    Terms { words, cut }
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

/// The expression the index understands for these words: each word is a quoted piece, a long word only by its
/// first letters, and the pieces are joined with OR. A piece that an earlier word already gave is left out, so two
/// words with the same start weigh as one. The words hold only letters, digits and marks, so nothing in them can
/// be taken for syntax; the only star is the one written here after the closing quote.
pub(crate) fn expression(words: &[String]) -> String {
    let mut pieces: Vec<String> = Vec::new();
    for word in words {
        let next = piece(word);
        if !pieces.contains(&next) {
            pieces.push(next);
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
        assert_eq!(
            words(&["col:printer", "-a_b"]),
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
        assert_eq!(words(&["NEAR(a b)"]), ["near", "a", "b"]);
        assert_eq!(words(&["a\"b"]), ["a", "b"]);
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
        assert_eq!(expression(&both), "\"printer\" OR \"setup\"");
    }

    fn expression_of(typed: &[&str]) -> String {
        expression(&words(typed))
    }

    fn piece_of(word: &str) -> String {
        expression(&[word.to_owned()])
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
        expression.split(" OR ").all(|piece| {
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
        let joined = expression(&found.words);
        assert!(joined.contains("\"w28\""), "{joined}");
        assert!(!joined.contains("\"w29\""), "{joined}");
        assert_eq!(joined.matches("\"relocat\"*").count(), 1);
        let hundred = "x".repeat(MAX_TERM_LETTERS);
        let at_the_limit = terms(std::slice::from_ref(&hundred));
        assert!(!at_the_limit.cut);
        assert_eq!(expression_of(&[&hundred]), "\"xxxxxxx\"*");
        let beyond = terms(&[format!("{hundred}x")]);
        assert!(beyond.cut);
        assert_eq!(expression(&beyond.words), "\"xxxxxxx\"*");
        assert!(!terms(&["relocating".to_owned()]).cut);
    }
}
