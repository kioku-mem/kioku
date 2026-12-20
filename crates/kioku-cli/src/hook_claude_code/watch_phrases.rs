//! The phrases of the house that sound like a correction: the file where the owner of the house writes them, how a message
//! is compared with them, and the quote that the line of the watch carries. The program carries no phrase of any language.

use super::figures::{
    MESSAGE_LETTERS, PHRASE_LETTERS, PHRASES_BYTES, PHRASES_DIR, PHRASES_MAX, QUOTE_BEFORE,
    QUOTE_LETTERS,
};
use crate::hook_stop_text::quote;
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// The phrases of a house: each one in lowercase, with the blanks in a row made one.
#[derive(Debug, Default)]
pub(crate) struct Phrases {
    list: Vec<Vec<char>>,
}

/// A text in lowercase letter by letter, with the place of each letter in the text it came from.
struct Lowered {
    letters: Vec<char>,
    origin: Vec<usize>,
}

/// The phrases of the house `home` that the file `watch/<file>` of its folder `.kioku` holds. A file that does not exist,
/// cannot be read, is a folder, is longer than the most it may be or is not UTF-8 gives no phrases.
pub(crate) fn load(home: &Path, file: &str) -> Phrases {
    read_file(home, file).map_or_else(Phrases::default, |text| parse(&text))
}

fn read_file(home: &Path, file: &str) -> Option<String> {
    let mut path = home.join(kioku_core::home::MARK_DIR);
    path.extend([PHRASES_DIR, file]);
    if !std::fs::metadata(&path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(&path)
        .ok()?
        .take(PHRASES_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if u64::try_from(bytes.len()).ok()? > PHRASES_BYTES {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// The phrases of a text: one for each line that is not blank and does not begin with `#`, with the blanks at the sides
/// taken away and the ones inside made one. A mark of order of UTF-8 at the beginning of the text is taken away, and a
/// line ends with `\n`, `\r\n` or `\r`. A phrase of more than 80 letters is skipped, and only the first 200 are kept.
fn parse(text: &str) -> Phrases {
    let list = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|phrase| phrase.chars().count() <= PHRASE_LETTERS)
        .take(PHRASES_MAX)
        .map(|phrase| lowered(&phrase.chars().collect::<Vec<_>>()).letters)
        .collect();
    Phrases { list }
}

fn lowered(letters: &[char]) -> Lowered {
    let mut done = Lowered {
        letters: Vec::new(),
        origin: Vec::new(),
    };
    for (at, letter) in letters.iter().enumerate() {
        for low in letter.to_lowercase() {
            done.letters.push(low);
            done.origin.push(at);
        }
    }
    done
}

/// The first `MESSAGE_LETTERS` letters of a text, with the blanks in a row made one.
fn shown(text: &str) -> Vec<char> {
    let mut letters: Vec<char> = Vec::new();
    for letter in text.chars().take(MESSAGE_LETTERS) {
        if !letter.is_whitespace() {
            letters.push(letter);
        } else if letters.last() != Some(&' ') {
            letters.push(' ');
        }
    }
    letters
}

/// Whether the letters from `at` to `at + len` stand in whole words: what is right before and right after is not a letter
/// or a digit, or is the edge of the text.
fn whole(letters: &[char], at: usize, len: usize) -> bool {
    let before = at.checked_sub(1).and_then(|place| letters.get(place));
    let after = letters.get(at.saturating_add(len));
    !before.is_some_and(|letter| letter.is_alphanumeric())
        && !after.is_some_and(|letter| letter.is_alphanumeric())
}

/// Where the phrase first falls in whole words in the letters, if it does.
fn find(letters: &[char], phrase: &[char]) -> Option<usize> {
    if phrase.is_empty() {
        return None;
    }
    letters
        .windows(phrase.len())
        .enumerate()
        .find(|(at, window)| *window == phrase && whole(letters, *at, phrase.len()))
        .map(|(at, _)| at)
}

impl Phrases {
    /// The phrases of both, each one as it was read.
    pub(crate) fn with(mut self, other: Self) -> Self {
        self.list.extend(other.list);
        self
    }

    /// The quote of a message that has a phrase of the house in the first 1500 letters of its text, or `None` when it has
    /// none. The quote is the text where the first phrase that falls stands, from at most 30 letters before it and for at
    /// most 100 letters, as data that a person wrote.
    pub(crate) fn quote_of(&self, message: &str) -> Option<String> {
        let letters = shown(message);
        let low = lowered(&letters);
        let at = self
            .list
            .iter()
            .filter_map(|phrase| find(&low.letters, phrase))
            .min()?;
        let start = low.origin.get(at).copied()?.saturating_sub(QUOTE_BEFORE);
        let cut: String = letters.iter().skip(start).take(QUOTE_LETTERS).collect();
        Some(quote(&cut, QUOTE_LETTERS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phrases(text: &str) -> Phrases {
        parse(text)
    }

    // a phrase is a line that is not blank and not a comment, with the blanks in a row made one and in lowercase; the
    // list stops at 200 and a phrase of more than 80 letters is skipped.
    #[test]
    fn a_phrase_is_what_is_left_of_a_line() {
        let found = phrases("# c\n\n  Stop   IT \r\n").list;
        assert_eq!(found, vec!["stop it".chars().collect::<Vec<_>>()]);
        let names: Vec<String> = (0..250).map(|n| format!("p{n}")).collect();
        let many = names.join("\n");
        assert_eq!(phrases(&many).list.len(), 200);
        let long = format!("{}\nok\n", "x".repeat(81));
        assert_eq!(phrases(&long).list.len(), 1);
        let edge = format!("{}\n", "\u{e9}".repeat(80));
        assert_eq!(phrases(&edge).list.len(), 1);
    }

    // the quote begins at most 30 letters before the phrase, is at most 100 letters long and is escaped.
    #[test]
    fn the_quote_is_cut_and_escaped() {
        let found = phrases("rush ahead\n");
        let message = format!("{} Rush   Ahead \"x\" {}", "a".repeat(40), "b".repeat(200));
        let quoted = found.quote_of(&message).unwrap_or_default();
        let inside = quoted.trim_matches('"');
        let before = inside.split("Rush").next().unwrap_or_default();
        assert_eq!(before.chars().filter(|c| *c == 'a').count(), 29);
        assert!(inside.contains("Rush Ahead \\\"x\\\""), "{quoted}");
        assert!(quoted.chars().count() <= 100 + 2 + 2);
        assert_eq!(found.quote_of("nothing here"), None);
    }

    // only whole words count, and the first 1500 letters are read.
    #[test]
    fn whole_words_inside_the_first_1500_letters() {
        let found = phrases("stop\n");
        assert!(found.quote_of("nonstop").is_none());
        assert!(found.quote_of("stop.").is_some());
        assert!(found.quote_of("nonstop but stop").is_some());
        assert!(
            found
                .quote_of(&format!("{} stop", "q".repeat(1495)))
                .is_some()
        );
        assert!(
            found
                .quote_of(&format!("{} stop", "q".repeat(1496)))
                .is_none()
        );
    }
}
