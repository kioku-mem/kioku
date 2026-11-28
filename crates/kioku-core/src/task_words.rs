//! The words of a task title, and what makes two titles the same or alike. The program carries no language: a
//! word is a run of letters and digits, with capitals and the marks of Latin letters taken off.

use std::collections::BTreeSet;

/// How much of the shorter title another title shares.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Likeness {
    /// How many distinct words the two titles share.
    pub shared: usize,
    /// How many distinct words the shorter title has.
    pub shortest: usize,
    /// How many distinct words the longer title has.
    pub longest: usize,
}

/// The marks of Latin letters in the order of the code points U+00E0 to U+00FF, as the plain letter each one
/// stands for; a dot means the code point is left as it is.
const LATIN_1: &str = "aaaaaa.ceeeeiiiidnooooo.ouuuuy.y";
/// The same for the code points U+0100 to U+017F.
const LATIN_A: &str = "aaaaaaccccccccddddeeeeeeeeeegggggggghhhhiiiiiiiiii..jjkk.llllllllllnnnnnnn..oooooo..rrrrrrssssssssttttttuuuuuuuuuuuuwwyyyzzzzzzs";

fn plain_letter(c: char) -> char {
    let code = u32::from(c);
    let (table, start) = match code {
        0xe0..=0xff => (LATIN_1, 0xe0),
        0x100..=0x17f => (LATIN_A, 0x100),
        _ => return c,
    };
    let offset = usize::try_from(code.saturating_sub(start)).unwrap_or(usize::MAX);
    table
        .chars()
        .nth(offset)
        .filter(|plain| *plain != '.')
        .unwrap_or(c)
}

fn put_letter(c: char, word: &mut String) {
    match c {
        '\u{e6}' => word.push_str("ae"),
        '\u{153}' => word.push_str("oe"),
        '\u{df}' => word.push_str("ss"),
        _ => word.push(plain_letter(c)),
    }
}

/// The distinct words of a title, sorted.
#[must_use]
pub fn words(title: &str) -> Vec<String> {
    let mut found = BTreeSet::new();
    let mut word = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        if c.is_alphanumeric() {
            put_letter(c, &mut word);
        } else if !word.is_empty() {
            found.insert(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        found.insert(word);
    }
    found.into_iter().collect()
}

pub(crate) fn text_without_extra_spaces(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Whether two titles are the same: the same words in any order; or, when one of them has no word, the same text
/// without capitals or extra spaces.
#[must_use]
pub fn same(one: &str, other: &str) -> bool {
    let (first, second) = (words(one), words(other));
    if first.is_empty() || second.is_empty() {
        return text_without_extra_spaces(one) == text_without_extra_spaces(other);
    }
    first == second
}

/// How alike two lists of words, as `words` makes them, are; `None` when one of them is empty.
#[must_use]
pub fn compare(one: &[String], other: &[String]) -> Option<Likeness> {
    if one.is_empty() || other.is_empty() {
        return None;
    }
    let shared = one
        .iter()
        .filter(|word| other.binary_search(word).is_ok())
        .count();
    Some(Likeness {
        shared,
        shortest: one.len().min(other.len()),
        longest: one.len().max(other.len()),
    })
}

/// How alike two titles are, or `None` when one of them has no word.
#[must_use]
pub fn likeness(one: &str, other: &str) -> Option<Likeness> {
    compare(&words(one), &words(other))
}

impl Likeness {
    /// Whether the titles are alike: they share more than half of the words of the shorter one.
    #[must_use]
    pub fn alike(self) -> bool {
        self.shared.saturating_mul(2) > self.shortest
    }

    /// Whether this likeness is closer than `other`: a bigger part of the shorter title is shared, and between two
    /// that share the same part, the one with the shorter longer title.
    #[must_use]
    pub fn closer_than(self, other: Self) -> bool {
        let mine = self.shared.saturating_mul(other.shortest);
        let theirs = other.shared.saturating_mul(self.shortest);
        mine > theirs || (mine == theirs && self.longest < other.longest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn a_word_is_a_run_of_letters_and_digits_in_lowercase() {
        assert_eq!(words("Fix the PRINTER"), list(&["fix", "printer", "the"]));
        assert_eq!(words("Printer: THE fix."), list(&["fix", "printer", "the"]));
        assert_eq!(words("a-b_c 12/3"), list(&["12", "3", "a", "b", "c"]));
        assert_eq!(words("fix fix FIX"), list(&["fix"]));
        assert!(words("  ... --- ").is_empty());
        assert!(words("").is_empty());
    }

    #[test]
    fn the_marks_of_latin_letters_are_taken_off() {
        assert_eq!(words("Caf\u{e9} MEN\u{dc}"), list(&["cafe", "menu"]));
        assert_eq!(words("cafe\u{301} menu"), list(&["cafe", "menu"]));
        assert_eq!(
            words("Se\u{f1}or \u{141}\u{f3}d\u{17a}"),
            list(&["lodz", "senor"])
        );
        assert_eq!(
            words("stra\u{df}e \u{e6}on \u{153}uvre"),
            list(&["aeon", "oeuvre", "strasse"])
        );
        assert_eq!(
            words("\u{3b1}\u{3b2}\u{3b3} \u{43f}\u{440}"),
            list(&["\u{3b1}\u{3b2}\u{3b3}", "\u{43f}\u{440}"])
        );
    }

    #[test]
    fn two_titles_are_the_same_by_their_words_in_any_order() {
        assert!(same("Fix the printer", "fix   the PRINTER"));
        assert!(same("Fix the printer", "the printer, fix"));
        assert!(same("Cafe menu", "Caf\u{e9} MENU"));
        assert!(!same("Fix the printer", "Fix the old printer"));
        assert!(!same("Fix the printer", "Fix printer"));
    }

    #[test]
    fn a_title_with_no_word_is_the_same_only_as_its_own_text() {
        assert!(same("...", " ... "));
        assert!(same("!!", "!!"));
        assert!(!same("...", "---"));
        assert!(!same("...", "fix"));
        assert!(!same("", "fix"));
    }

    #[test]
    fn titles_are_alike_when_they_share_more_than_half_of_the_shorter_one() {
        let alike = |a: &str, b: &str| likeness(a, b).is_some_and(Likeness::alike);
        assert!(alike("Fix the old printer", "Fix the printer"));
        assert!(alike("Fix the printer", "Fix the old printer"));
        assert!(!alike("Sell printer", "Fix the printer"));
        assert!(alike("Fix printer now", "Fix printer"));
        assert!(!alike("Buy the toner", "Fix the printer"));
        assert!(likeness("...", "Fix").is_none());
        assert_eq!(
            likeness("Fix the old printer", "Fix the printer"),
            Some(Likeness {
                shared: 3,
                shortest: 3,
                longest: 4
            })
        );
    }

    #[test]
    fn closer_means_a_bigger_part_of_the_shorter_title_and_then_a_shorter_longer_title() {
        let like = |shared, shortest, longest| Likeness {
            shared,
            shortest,
            longest,
        };
        assert!(like(2, 2, 2).closer_than(like(2, 3, 3)));
        assert!(!like(2, 3, 3).closer_than(like(2, 2, 2)));
        assert!(like(3, 3, 4).closer_than(like(3, 3, 5)));
        assert!(!like(3, 3, 5).closer_than(like(3, 3, 4)));
        assert!(!like(3, 3, 4).closer_than(like(3, 3, 4)));
    }
}
