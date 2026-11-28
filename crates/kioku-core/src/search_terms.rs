//! The words of a search: what a person typed, taken apart so that it can never act as the syntax of the index.

/// The most distinct words one search looks for; the rest are left out.
pub const MAX_TERMS: usize = 32;
/// The most letters of one word; the rest of a longer word is left out.
pub const MAX_TERM_LETTERS: usize = 100;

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

/// The expression the index understands for these words: each word is a quoted string and they are joined with
/// OR. The words hold only letters and digits, so nothing in them can be taken for syntax.
pub(crate) fn expression(words: &[String]) -> String {
    words
        .iter()
        .map(|word| format!("\"{word}\""))
        .collect::<Vec<_>>()
        .join(" OR ")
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
}
