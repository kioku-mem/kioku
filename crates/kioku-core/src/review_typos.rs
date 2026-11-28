//! Typos: a word that sits in one or two memories of a drawer and is a key or two away from a word that sits in
//! three or more, when the two are not the same word in another form. The program holds no list of words or endings:
//! two words are the same word in other forms when the language of the house gives them the same stem.

use crate::corpus::MemoryRow;
use crate::review::{Asked, fix_memory, ordered};
use crate::stems;
use std::collections::{BTreeMap, HashMap};

/// The least letters of a word that can be a typo, and of a word that is looked at at all.
const RARE_LETTERS: usize = 5;
const WORD_LETTERS: usize = 4;
/// A word is rare when it is in at most this many memories, and common when it is in at least `COMMON`.
const RARE: usize = 2;
const COMMON: usize = 3;

/// The runs of letters of a text with at least four, in lowercase.
fn words(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphabetic() {
            word.push(c);
        } else if !word.is_empty() {
            found.push(std::mem::take(&mut word));
        }
    }
    found.push(word);
    found
        .into_iter()
        .filter(|word| word.chars().count() >= WORD_LETTERS)
        .collect()
}

/// Whether two words are at most `most` keys apart: how many letters must be put in, taken out or changed. Words
/// that differ in length by more than `most` are never within it.
pub(crate) fn within(one: &[char], other: &[char], most: usize) -> Option<usize> {
    if one.len().abs_diff(other.len()) > most {
        return None;
    }
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (i, a) in one.iter().enumerate() {
        let mut diagonal = row.first().copied()?;
        *row.first_mut()? = i.saturating_add(1);
        let mut best = row.first().copied()?;
        for (j, b) in other.iter().enumerate() {
            let above = row.get(j.saturating_add(1)).copied()?;
            let left = row.get(j).copied()?;
            let cost = usize::from(a != b);
            let here = above
                .saturating_add(1)
                .min(left.saturating_add(1))
                .min(diagonal.saturating_add(cost));
            *row.get_mut(j.saturating_add(1))? = here;
            diagonal = above;
            best = best.min(here);
        }
        if best > most {
            return None;
        }
    }
    row.last().copied().filter(|keys| *keys <= most)
}

/// In which memories, as places of the list, each word is, and how many.
fn spread(rows: &[MemoryRow]) -> BTreeMap<String, Vec<usize>> {
    let mut found: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (place, row) in rows.iter().enumerate() {
        for word in words(&row.text()) {
            let holders = found.entry(word).or_default();
            if holders.last() != Some(&place) {
                holders.push(place);
            }
        }
    }
    found
}

/// The word of `commons` that `rare` is a typo of: the closest, then the one in more memories, then the first.
fn likeness<'a>(
    asked: &Asked<'_>,
    rare: &str,
    commons: &'a BTreeMap<String, Vec<usize>>,
    stems_of: &mut HashMap<String, Option<String>>,
) -> Option<(&'a String, usize)> {
    let letters: Vec<char> = rare.chars().collect();
    let most = if letters.len() <= 6 { 1 } else { 2 };
    let mut stem = |word: &str| {
        stems_of
            .entry(word.to_owned())
            .or_insert_with(|| stems::words(word, asked.language).into_iter().next())
            .clone()
    };
    let own = stem(rare)?;
    let mut best: Option<(usize, std::cmp::Reverse<usize>, &String)> = None;
    for (word, holders) in commons {
        let other: Vec<char> = word.chars().collect();
        let Some(keys) = within(&letters, &other, most) else {
            continue;
        };
        if word == rare || stem(word).is_none_or(|theirs| theirs == own) {
            continue;
        }
        let candidate = (keys, std::cmp::Reverse(holders.len()), word);
        if best.as_ref().is_none_or(|now| candidate < *now) {
            best = Some(candidate);
        }
    }
    best.map(|(_, std::cmp::Reverse(count), word)| (word, count))
}

fn times(count: usize) -> String {
    format!("{count} time{}", if count == 1 { "" } else { "s" })
}

fn line(
    asked: &Asked<'_>,
    drawer: &str,
    rows: &[MemoryRow],
    found: (&str, &[usize], &str, usize),
) -> Option<String> {
    let (rare, holders, common, common_count) = found;
    let first = rows.get(*holders.first()?)?;
    let numbers: Vec<String> = holders
        .iter()
        .filter_map(|place| rows.get(*place))
        .map(|row| format!("#{}", row.id))
        .collect();
    Some(format!(
        "\"{rare}\" in {} ({}) looks like \"{common}\" ({common_count} times) | fix: {}{}",
        numbers.join(", "),
        times(holders.len()),
        fix_memory(&first.owner, asked.caller, first.id),
        asked.tail(drawer)
    ))
}

/// The typos of one drawer, each with the number of the first memory it is in and its word.
fn typos_of(asked: &Asked<'_>, drawer: &str, rows: &[MemoryRow]) -> Vec<((i64, String), String)> {
    let all = spread(rows);
    let commons: BTreeMap<String, Vec<usize>> = all
        .iter()
        .filter(|(_, holders)| holders.len() >= COMMON)
        .map(|(word, holders)| (word.clone(), holders.clone()))
        .collect();
    let mut stems_of = HashMap::new();
    let mut found = Vec::new();
    for (word, holders) in &all {
        if holders.len() > RARE || word.chars().count() < RARE_LETTERS {
            continue;
        }
        let Some((common, count)) = likeness(asked, word, &commons, &mut stems_of) else {
            continue;
        };
        let Some(text) = line(asked, drawer, rows, (word, holders, common, count)) else {
            continue;
        };
        let lowest = holders
            .first()
            .and_then(|place| rows.get(*place))
            .map_or(0, |row| row.id);
        found.push(((lowest, word.clone()), text));
    }
    found
}

/// The typos of every drawer, by the lowest number of the memory they are in and then by the word. A house with no
/// language has none: what a typo is depends on the language.
pub(crate) fn cases(asked: &Asked<'_>, memories: &[(String, Vec<MemoryRow>)]) -> Vec<String> {
    if asked.language == crate::language::Language::None {
        return Vec::new();
    }
    ordered(
        memories
            .iter()
            .flat_map(|(drawer, rows)| typos_of(asked, drawer, rows))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(one: &str, other: &str, most: usize) -> Option<usize> {
        let (a, b): (Vec<char>, Vec<char>) = (one.chars().collect(), other.chars().collect());
        within(&a, &b, most)
    }

    #[test]
    fn two_words_are_within_the_keys_that_were_changed_put_in_or_taken_out() {
        assert_eq!(keys("foudry", "foundry", 1), Some(1));
        assert_eq!(keys("frunace", "furnace", 2), Some(2));
        assert_eq!(keys("frunace", "furnace", 1), None);
        assert_eq!(keys("gander", "garden", 1), None);
        assert_eq!(keys("gander", "garden", 2), Some(2));
        assert_eq!(keys("same", "same", 1), Some(0));
        assert_eq!(keys("abcd", "abcdefg", 2), None);
        assert_eq!(keys("kitten", "sitting", 2), None);
        assert_eq!(keys("kitten", "sitting", 3), Some(3));
    }

    #[test]
    fn a_word_is_a_run_of_four_letters_or_more_in_lowercase_and_digits_cut_it() {
        assert_eq!(
            words("The Foundry crew12cast it"),
            ["foundry", "crew", "cast"].map(str::to_owned)
        );
        assert!(words("a bc def").is_empty());
        assert!(words("").is_empty());
    }
}
