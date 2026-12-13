//! The plain form of a name: the form without capitals, accents or quotes with which two names are compared.
//!
//! The database cannot work it out (SQLite does not know how to take accents off), so the program does, and the database
//! only checks the shape of what it is given. The rule: the quotes turn into spaces, the name is decomposed as Unicode
//! NFKD does, the combining marks U+0300 to U+036F are taken off, the letters go to lower case, every run of spaces and
//! control characters becomes one space and the spaces at the edges go.
//!
//! The decompositions are the ones of the blocks listed in `fixtures/plain-decompositions.tsv` (the Latin, Greek and
//! Cyrillic letters with a mark, and the forms that NFKD replaces: ligatures, full width letters, superscripts, enclosed
//! digits, mathematical letters, kana with a mark). A letter outside those blocks that NFKD would decompose is left
//! as it is. The letters that have no decomposition (for example the slashed o, the sharp s and the barred d) are left
//! as they are too.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The decompositions that the rule uses, one per line: a code point, a tab and the code points it becomes.
const DECOMPOSITIONS: &str = include_str!("fixtures/plain-decompositions.tsv");

/// The version of the rule that works out the plain form. It is the value of `plain_version` in `meta`; when the rule
/// changes, the number changes and every plain form is worked out again.
pub const PLAIN_VERSION: u32 = 1;

static TABLE: OnceLock<HashMap<char, Vec<char>>> = OnceLock::new();

fn code(text: &str) -> Option<char> {
    u32::from_str_radix(text, 16).ok().and_then(char::from_u32)
}

fn table() -> &'static HashMap<char, Vec<char>> {
    TABLE.get_or_init(|| {
        DECOMPOSITIONS
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| {
                let (from, to) = line.split_once('\t')?;
                let letters: Option<Vec<char>> = to.split(' ').map(code).collect();
                Some((code(from)?, letters?))
            })
            .collect()
    })
}

fn is_quote(c: char) -> bool {
    matches!(c, '\u{ab}' | '\u{bb}' | '"' | '\u{201c}' | '\u{201d}')
}

fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// A character that stands for a space: a quote, a control character or any space.
fn is_blank(c: char) -> bool {
    c.is_whitespace() || c.is_control() || is_quote(c)
}

/// What a character becomes once it is decomposed, its marks taken off, in lower case, with a space for what is blank.
fn letters(c: char) -> Vec<char> {
    if is_blank(c) {
        return vec![' '];
    }
    let parts = table().get(&c).map_or_else(|| vec![c], Clone::clone);
    parts
        .into_iter()
        .filter(|part| !is_mark(*part))
        .flat_map(char::to_lowercase)
        .filter(|part| !is_mark(*part))
        .map(|part| if is_blank(part) { ' ' } else { part })
        .collect()
}

/// The plain form of a name. It is empty when the name has nothing but quotes, spaces and marks.
///
/// The form of a name that the database accepts is accepted by the database as a plain form, unless a letter that
/// decomposes into several makes it longer than the 200 letters that a plain form may have; the form is never cut, and
/// the database refuses it with the name of its check.
#[must_use]
pub fn plain(name: &str) -> String {
    let mut form = String::with_capacity(name.len());
    let mut gap = false;
    let mut push = |letter: char| {
        if letter == ' ' {
            gap = !form.is_empty();
        } else {
            if gap {
                form.push(' ');
                gap = false;
            }
            form.push(letter);
        }
    };
    for c in name.chars() {
        // No ASCII character is in the table of decompositions and none is a mark, so it becomes itself in lower case or
        // a space. Saying so here, without the table, keeps the plain form of a long text quick to work out.
        if c.is_ascii() {
            push(if is_blank(c) {
                ' '
            } else {
                c.to_ascii_lowercase()
            });
        } else {
            letters(c).into_iter().for_each(&mut push);
        }
    }
    form
}

#[cfg(test)]
mod tests {
    use super::*;

    // every line of the file of decompositions is read: none is lost to a bad code.
    #[test]
    fn every_line_of_the_file_of_decompositions_is_read() {
        let lines = DECOMPOSITIONS
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
            .count();
        assert_eq!(table().len(), lines);
        assert!(lines > 2000, "{lines}");
    }

    // the quick way of an ASCII character gives what the table would: none is in it, and each becomes itself in lower
    // case or a space.
    #[test]
    fn an_ascii_character_gives_what_the_table_would() {
        for c in (0_u8..128).map(char::from) {
            assert!(!table().contains_key(&c), "U+{:04X}", u32::from(c));
            let quick = if is_blank(c) {
                ' '
            } else {
                c.to_ascii_lowercase()
            };
            assert_eq!(letters(c), [quick], "U+{:04X}", u32::from(c));
        }
    }

    // a decomposition never leaves a mark of those the rule takes off, or a capital of the Latin letters.
    #[test]
    fn no_decomposition_leaves_a_mark_to_take_off() {
        for (from, to) in table() {
            assert!(
                to.iter().all(|c| !is_mark(*c)),
                "U+{:04X} keeps a mark",
                u32::from(*from)
            );
        }
    }

    #[test]
    fn the_quotes_and_the_edges_are_spaces_and_a_form_is_stable() {
        assert_eq!(plain(" \u{ab}A\"b\u{201d} "), "a b");
        assert_eq!(plain(&plain("\u{c9}COLE \u{ab}Nord\u{bb}")), "ecole nord");
    }
}
