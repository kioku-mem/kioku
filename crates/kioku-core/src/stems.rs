//! What a word is when two texts are compared, according to the language of the house, and how alike two texts are.
//! Without a language a word is the whole word, as `task_words::words` makes it. With one, a word is its stem by the
//! Snowball algorithm of the language, and the empty words of the language do not count.

use crate::language::Language;
use crate::task_words::{self, Likeness};
use frostem::{Algorithm, Stemmer};
use std::collections::{BTreeSet, HashSet};
use std::sync::OnceLock;

const SPANISH_EMPTY: &str = include_str!("fixtures/spanish-stop.txt");
const ENGLISH_EMPTY: &str = include_str!("fixtures/english-stop.txt");

/// The lists are read the first time a language asks for them, and never for a house with no language.
static SPANISH_LIST: OnceLock<HashSet<&'static str>> = OnceLock::new();
static ENGLISH_LIST: OnceLock<HashSet<&'static str>> = OnceLock::new();

/// What a language adds to a word: the algorithm that gives its stem and the words that do not count.
struct Rules {
    stemmer: Stemmer,
    empty: &'static HashSet<&'static str>,
}

fn rules(language: Language) -> Option<Rules> {
    let (algorithm, slot, text) = match language {
        Language::None => return None,
        Language::Spanish => (Algorithm::Spanish, &SPANISH_LIST, SPANISH_EMPTY),
        Language::English => (Algorithm::English, &ENGLISH_LIST, ENGLISH_EMPTY),
    };
    Some(Rules {
        stemmer: Stemmer::new(algorithm),
        empty: slot.get_or_init(|| text.lines().filter(|word| !word.is_empty()).collect()),
    })
}

fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// The runs of letters and digits of a text, in lowercase, with the marks of the letters left as they are.
fn runs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() || (is_mark(c) && !word.is_empty()) {
            word.push(c);
        } else if !word.is_empty() {
            found.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        found.push(word);
    }
    found
}

/// The distinct words of a text in the language of the house, sorted.
#[must_use]
pub fn words(text: &str, language: Language) -> Vec<String> {
    let Some(rules) = rules(language) else {
        return task_words::words(text);
    };
    runs(text)
        .into_iter()
        .filter(|word| !rules.empty.contains(word.as_str()))
        .map(|word| rules.stemmer.stem(&word).into_owned())
        .filter(|stem| !stem.is_empty())
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

/// Whether two texts are the same: the same words in any order; or, when one of them has no word, the same text
/// without capitals or extra spaces.
#[must_use]
pub fn same(one: &str, other: &str, language: Language) -> bool {
    same_words(&words(one, language), &words(other, language), one, other)
}

/// The same as `same`, for texts whose words are already at hand.
#[must_use]
pub fn same_words(first: &[String], second: &[String], one: &str, other: &str) -> bool {
    if first.is_empty() || second.is_empty() {
        return task_words::text_without_extra_spaces(one)
            == task_words::text_without_extra_spaces(other);
    }
    first == second
}

/// How alike two texts are: the words they share and the words of the shorter one. `None` when one of them has no
/// word: it is like nothing, not even a text with no word either.
#[must_use]
pub fn likeness(one: &str, other: &str, language: Language) -> Option<Likeness> {
    task_words::compare(&words(one, language), &words(other, language))
}

impl Likeness {
    /// Whether the texts share 0.35 or more of the words of the shorter one. Whole numbers only: 7 of 20 is
    /// exactly 0.35 and counts.
    #[must_use]
    pub fn reaches_task_floor(self) -> bool {
        self.shared.saturating_mul(20) >= self.shortest.saturating_mul(7)
    }

    /// Whether the texts share 0.7 or more of the words of the shorter one. Whole numbers only: 7 of 10 is exactly
    /// 0.7 and counts.
    #[must_use]
    pub fn reaches_drawer_floor(self) -> bool {
        self.shared.saturating_mul(10) >= self.shortest.saturating_mul(7)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPANISH_STOP: &str = include_str!("fixtures/spanish-stop.txt");
    const ENGLISH_STOP: &str = include_str!("fixtures/english-stop.txt");
    const SPANISH_WORDS: &str = include_str!("../tests/fixtures/spanish-words.tsv");
    const ENGLISH_WORDS: &str = include_str!("../tests/fixtures/english-words.tsv");
    const SPANISH_DIFFERENCES: &str = include_str!("../tests/fixtures/spanish-differences.tsv");
    const ENGLISH_DIFFERENCES: &str = include_str!("../tests/fixtures/english-differences.tsv");

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    fn rows(table: &str) -> Vec<(&str, &str)> {
        table
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect()
    }

    #[test]
    fn without_a_language_a_word_is_the_whole_word_as_it_always_was() {
        for text in [
            "Fixing the printers",
            "Caf\u{e9} MEN\u{dc} cafe\u{301}",
            "a-b_c 12/3 ... the of",
            "",
            "!!!",
        ] {
            assert_eq!(
                words(text, Language::None),
                task_words::words(text),
                "{text}"
            );
        }
        assert_eq!(
            words("Fixing the printers", Language::None),
            list(&["fixing", "printers", "the"])
        );
    }

    #[test]
    fn with_a_language_a_word_is_its_stem_and_the_empty_words_do_not_count() {
        assert_eq!(
            words("The printers are Fixing", Language::English),
            list(&["fix", "printer"])
        );
        assert_eq!(
            words("fix FIX Fixing fixed", Language::English),
            list(&["fix"])
        );
        assert!(words("the of a to", Language::English).is_empty());
        assert!(words("  ... --- ", Language::English).is_empty());
        assert!(words("", Language::Spanish).is_empty());
    }

    #[test]
    fn with_a_language_the_marks_of_the_letters_stay() {
        assert!(words("m\u{e1}s", Language::Spanish).is_empty());
        assert_eq!(words("mas", Language::Spanish), list(&["mas"]));
        assert!(words("s\u{ed}", Language::Spanish).is_empty());
        assert_eq!(words("si", Language::Spanish), list(&["si"]));
        assert_eq!(
            words("informaci\u{f3}n", Language::Spanish),
            list(&["inform"])
        );
        // a mark that is a character of its own belongs to the word it follows
        assert_eq!(words("ma\u{301}s", Language::Spanish).len(), 1);
    }

    #[test]
    fn digits_are_words_and_keep_what_the_algorithm_gives_them() {
        assert_eq!(
            words("2026 12/3", Language::English),
            list(&["12", "2026", "3"])
        );
        assert_eq!(words("a1b2", Language::English), list(&["a1b2"]));
    }

    #[test]
    fn every_empty_word_of_the_lists_disappears() {
        for (language, text) in [
            (Language::Spanish, SPANISH_STOP),
            (Language::English, ENGLISH_STOP),
        ] {
            for word in text.lines() {
                assert!(words(word, language).is_empty(), "{word}");
            }
            assert!(text.lines().count() > 100);
        }
        assert_eq!(SPANISH_STOP.lines().count(), 313);
        assert_eq!(ENGLISH_STOP.lines().count(), 127);
    }

    fn check_table(table: &str, language: Language) -> usize {
        for (word, stem) in rows(table) {
            let found = words(word, language);
            if stem == "-" {
                assert!(
                    found.is_empty(),
                    "{word}: {found:?} and the table says it is empty"
                );
            } else {
                assert_eq!(found, list(&[stem]), "{word}");
            }
        }
        rows(table).len()
    }

    #[test]
    fn every_spanish_word_of_the_table_has_the_stem_of_the_table() {
        assert!(check_table(SPANISH_WORDS, Language::Spanish) > 300);
    }

    #[test]
    fn every_english_word_of_the_table_has_the_stem_of_the_table() {
        assert!(check_table(ENGLISH_WORDS, Language::English) > 200);
    }

    // The Snowball of the library is newer than the one inside the tables: Spanish words without a mark that end in
    // -acion or -ucion are treated as if they had it. They are kept apart, with what the library gives.
    #[test]
    fn the_spanish_words_that_differ_from_the_tables_are_only_those_without_a_mark_in_acion_or_ucion()
     {
        for (word, stem) in rows(SPANISH_DIFFERENCES) {
            assert!(word.is_ascii(), "{word}");
            assert!(word.ends_with("acion") || word.ends_with("ucion"), "{word}");
            assert_eq!(words(word, Language::Spanish), list(&[stem]), "{word}");
            assert!(
                rows(SPANISH_WORDS).iter().all(|(known, _)| *known != word),
                "{word} is in both tables"
            );
        }
        assert!(!rows(SPANISH_DIFFERENCES).is_empty());
    }

    // The English of the library is newer than the one inside the tables: these words have another stem. Each row is
    // the word, the stem in the tables and the stem the library gives.
    #[test]
    fn the_english_words_that_differ_from_the_tables_give_what_the_library_gives() {
        for line in ENGLISH_DIFFERENCES.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            let [word, table, library] = parts[..] else {
                panic!("a row with three columns is needed: {line}");
            };
            assert_ne!(table, library, "{word}");
            assert_eq!(words(word, Language::English), list(&[library]), "{word}");
            assert!(
                rows(ENGLISH_WORDS).iter().all(|(known, _)| *known != word),
                "{word} is in both tables"
            );
        }
        assert!(ENGLISH_DIFFERENCES.lines().count() > 0);
    }

    #[test]
    fn a_text_is_a_set_of_distinct_words_in_order() {
        assert_eq!(
            words("Printers, printing; the PRINTER", Language::English),
            list(&["print", "printer"])
        );
        let found = words("zebra apple mango apple", Language::English);
        let mut sorted = found.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(found, sorted);
    }

    #[test]
    fn a_text_without_words_is_like_nothing() {
        for language in Language::ALL {
            assert_eq!(likeness("...", "fix the printer", language), None);
            assert_eq!(likeness("fix the printer", "!!!", language), None);
            assert_eq!(likeness("...", "...", language), None);
        }
        assert_eq!(likeness("the of", "the of", Language::English), None);
        assert!(likeness("the of", "the of", Language::None).is_some());
    }

    #[test]
    fn the_likeness_is_the_shared_words_and_the_words_of_the_shorter_text() {
        assert_eq!(
            likeness(
                "Fix the old printers now",
                "fixing a printer",
                Language::English
            ),
            Some(Likeness {
                shared: 2,
                shortest: 2,
                longest: 3
            })
        );
        assert_eq!(
            likeness(
                "Fix the old printers now",
                "fixing a printer",
                Language::None
            ),
            Some(Likeness {
                shared: 0,
                shortest: 3,
                longest: 5
            })
        );
    }

    #[test]
    fn the_floors_are_counted_with_whole_numbers_and_the_floor_counts() {
        let like = |shared, shortest| Likeness {
            shared,
            shortest,
            longest: shortest,
        };
        assert!(like(7, 20).reaches_task_floor());
        assert!(!like(7, 21).reaches_task_floor());
        assert!(like(8, 21).reaches_task_floor());
        assert!(like(7, 10).reaches_drawer_floor());
        assert!(!like(13, 20).reaches_drawer_floor());
        assert!(like(14, 20).reaches_drawer_floor());
        assert!(like(2, 4).reaches_task_floor());
        assert!(!like(2, 4).reaches_drawer_floor());
        assert!(!like(0, 5).reaches_task_floor());
        assert!(like(5, 5).reaches_task_floor() && like(5, 5).reaches_drawer_floor());
    }

    #[test]
    fn two_texts_are_the_same_by_their_words_in_any_order() {
        assert!(same(
            "Fixing the printers",
            "printer, fix",
            Language::English
        ));
        assert!(!same("Fixing the printers", "fix", Language::English));
        assert!(!same("Fixing the printers", "printer, fix", Language::None));
        assert!(same(
            "Fixing the printers",
            "the printers FIXING",
            Language::None
        ));
    }

    #[test]
    fn a_text_with_no_word_is_the_same_only_as_its_own_text() {
        assert!(same("The of", "  the   OF ", Language::English));
        assert!(!same("The of", "of the", Language::English));
        assert!(!same("The of", "fix", Language::English));
        assert!(same("...", " ... ", Language::Spanish));
        assert!(!same("...", "---", Language::Spanish));
    }
}
