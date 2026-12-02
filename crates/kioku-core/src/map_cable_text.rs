//! Reading what a person writes for a cable and for the retirement of one, and finding the phrases that a cable is said with in
//! the text of a memory. A cable is `<from> | <cable kind> | <to> | <state> | <phrase>[ | <second phrase>]`; the phrase of a
//! cable may hold the bar itself, so what follows the fourth bar is split only when the memory needs it.

use crate::error::{Error, Result};
use crate::map_lists::{CABLE_KINDS, ListEntry, STATES};
use crate::map_name::{ThingRef, control_free, read_ref};
use crate::render::escape_line;

/// The most letters that a phrase and a second phrase have: the database refuses more.
pub const MAX_PHRASE_LETTERS: usize = 2000;

/// A cable as it is written for `kioku wire`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CableSpec {
    /// The side it leaves from.
    pub from: ThingRef,
    /// Its kind, one of the list.
    pub kind: &'static str,
    /// The side it goes to.
    pub to: ThingRef,
    /// Its state, one of the list.
    pub state: &'static str,
    /// What follows the state: a phrase, or two phrases that the memory tells apart.
    pub phrases: String,
}

/// The retirement of the cables that join two things with a kind, as it is written for `kioku wire`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetireSpec {
    /// The side the cables leave from.
    pub from: ThingRef,
    /// Their kind, one of the list.
    pub kind: &'static str,
    /// The side they go to.
    pub to: ThingRef,
    /// What follows the three parts, when the memory denies the cables: a phrase, or two phrases that the memory tells apart.
    pub phrases: Option<String>,
}

const CABLE_USAGE: &str = "a cable is written \"<from> | <cable kind> | <to> | <state> | <phrase>[ | <second phrase>]\", with its five parts and none of them empty";
const RETIRE_USAGE: &str = "a --retire is written \"<from> | <cable kind> | <to>[ | <phrase>[ | <second phrase>]]\": its first three parts are not empty, it takes no state, and a phrase that follows is not empty";

fn values(list: &[ListEntry]) -> String {
    list.iter()
        .map(|entry| entry.value)
        .collect::<Vec<_>>()
        .join(", ")
}

fn listed(list: &[ListEntry], written: &str, (what, plural): (&str, &str)) -> Result<&'static str> {
    list.iter()
        .map(|entry| entry.value)
        .find(|value| *value == written)
        .ok_or_else(|| {
            Error::Usage(format!(
                "'{}' is not {what}; the {plural} are: {}",
                escape_line(written),
                values(list)
            ))
        })
}

/// A part of a cable that is not the phrase, without the spaces at its edges. A control character is looked for before the edges are
/// cut, so a tab or a line break at the edge is not lost.
fn edge_free<'a>(part: &'a str, what: &str) -> Result<&'a str> {
    control_free(part, what)?;
    Ok(part.trim())
}

/// Reads `--cable`.
///
/// # Errors
/// Returns a usage error when a part is missing or empty, when the kind or the state is not in its list, and the errors of
/// `read_ref` for each side.
pub fn read_cable(text: &str) -> Result<CableSpec> {
    let parts: Vec<&str> = text.splitn(5, '|').collect();
    let [from, kind, to, state, phrases] = parts.as_slice() else {
        return Err(Error::Usage(CABLE_USAGE.to_owned()));
    };
    let (from, kind) = (edge_free(from, "thing")?, edge_free(kind, "cable kind")?);
    let (to, state) = (edge_free(to, "thing")?, edge_free(state, "cable state")?);
    let phrases = phrases.trim();
    if [from, kind, to, state, phrases]
        .iter()
        .any(|part| part.is_empty())
    {
        return Err(Error::Usage(CABLE_USAGE.to_owned()));
    }
    let kind = listed(&CABLE_KINDS, kind, ("a kind of cable", "kinds of cable"))?;
    let state = listed(&STATES, state, ("a state of a cable", "states"))?;
    Ok(CableSpec {
        from: read_ref(from)?,
        kind,
        to: read_ref(to)?,
        state,
        phrases: phrases.to_owned(),
    })
}

/// Reads `--retire`.
///
/// # Errors
/// Returns a usage error when it has fewer than three parts, when one of the first three is empty, when the kind is not in the
/// list, when what follows them is empty or starts with a state (a `--retire` takes no state), and the errors of `read_ref` for
/// each side.
pub fn read_retire(text: &str) -> Result<RetireSpec> {
    let parts: Vec<&str> = text.splitn(4, '|').collect();
    let (from, kind, to, rest) = match parts.as_slice() {
        [from, kind, to] => (from, kind, to, None),
        [from, kind, to, rest] => (from, kind, to, Some(rest.trim())),
        _ => return Err(Error::Usage(RETIRE_USAGE.to_owned())),
    };
    let (from, kind) = (edge_free(from, "thing")?, edge_free(kind, "cable kind")?);
    let to = edge_free(to, "thing")?;
    if [from, kind, to].iter().any(|part| part.is_empty()) || rest.is_some_and(str::is_empty) {
        return Err(Error::Usage(RETIRE_USAGE.to_owned()));
    }
    let is_state = rest
        .and_then(|rest| rest.split('|').next())
        .is_some_and(|first| STATES.iter().any(|state| state.value == first.trim()));
    if is_state {
        return Err(Error::Usage(format!(
            "a --retire takes no state: what follows its three parts is a phrase of this memory, not one of {}",
            values(&STATES)
        )));
    }
    Ok(RetireSpec {
        from: read_ref(from)?,
        kind: listed(&CABLE_KINDS, kind, ("a kind of cable", "kinds of cable"))?,
        to: read_ref(to)?,
        phrases: rest.map(str::to_owned),
    })
}

/// The part of what follows the state that is not in the memory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Missing {
    /// The first phrase.
    First(String),
    /// The second phrase.
    Second(String),
    /// All that follows the state: no cut of it says which part is wrong.
    All(String),
}

/// The phrase and the second phrase, when there is one.
pub(crate) type Phrases = (String, Option<String>);

/// Tells the phrase from the second phrase in what follows the state: when all of it is in the memory it is one phrase (with its
/// bars), and when it is not, the first bar that leaves two parts that are both not empty and both in the memory cuts it in two.
/// When no bar does, the answer is the part that is not in the memory: of the first cut that leaves one part in the memory and
/// one that is not, and of all that follows the state when there is none.
pub(crate) fn split_phrases(rest: &str, memory: &str) -> std::result::Result<Phrases, Missing> {
    let rest = rest.trim();
    if memory.contains(rest) {
        return Ok((rest.to_owned(), None));
    }
    let mut culprit = None;
    for (at, _) in rest.match_indices('|') {
        let left = rest.get(..at).unwrap_or("").trim();
        let right = rest.get(at.saturating_add(1)..).unwrap_or("").trim();
        if left.is_empty() || right.is_empty() {
            continue;
        }
        match (memory.contains(left), memory.contains(right)) {
            (true, true) => return Ok((left.to_owned(), Some(right.to_owned()))),
            (true, false) if culprit.is_none() => culprit = Some(Missing::Second(right.to_owned())),
            (false, true) if culprit.is_none() => culprit = Some(Missing::First(left.to_owned())),
            _ => {}
        }
    }
    Err(culprit.unwrap_or_else(|| Missing::All(rest.to_owned())))
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// Whether `name` is in `text` as a whole word, both in their plain form: a name that starts with a letter, a digit or `_` has
/// none of them before it, and one that ends with one has none after it. A name that starts or ends with a symbol is not
/// checked on that side.
pub(crate) fn named_in(name: &str, text: &str) -> bool {
    let starts = name.chars().next().is_some_and(is_word);
    let ends = name.chars().next_back().is_some_and(is_word);
    let mut from = 0;
    while let Some(found) = text.get(from..).and_then(|rest| rest.find(name)) {
        let start = from.saturating_add(found);
        let end = start.saturating_add(name.len());
        let before = text
            .get(..start)
            .and_then(|head| head.chars().next_back())
            .is_none_or(|letter| !is_word(letter));
        let after = text
            .get(end..)
            .and_then(|tail| tail.chars().next())
            .is_none_or(|letter| !is_word(letter));
        if (!starts || before) && (!ends || after) {
            return true;
        }
        let step = text
            .get(start..)
            .and_then(|tail| tail.chars().next())
            .map_or(1, char::len_utf8);
        from = start.saturating_add(step);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_is_in_the_memory_is_one_phrase_with_its_bars() {
        let memory = "title\nFiring: a | b and more";
        assert_eq!(
            split_phrases("Firing: a | b and more", memory),
            Ok(("Firing: a | b and more".to_owned(), None))
        );
    }

    #[test]
    fn the_first_bar_that_leaves_two_phrases_in_the_memory_cuts() {
        let memory = "title\none two. three | four";
        assert_eq!(
            split_phrases("one two | three | four", memory),
            Ok(("one two".to_owned(), Some("three | four".to_owned())))
        );
    }

    #[test]
    fn a_bar_with_an_empty_side_is_part_of_the_phrase() {
        let memory = "title\nit is warm";
        assert_eq!(
            split_phrases("it is warm |", memory),
            Err(Missing::All("it is warm |".to_owned()))
        );
        assert_eq!(
            split_phrases("| it is warm", memory),
            Err(Missing::All("| it is warm".to_owned()))
        );
    }

    #[test]
    fn the_part_that_is_not_in_the_memory_is_named() {
        let memory = "title\nit is warm. the lathe";
        assert_eq!(
            split_phrases("it is cold | it is warm", memory),
            Err(Missing::First("it is cold".to_owned()))
        );
        // with two bars the first cut that leaves one part in the memory names everything before that bar
        assert_eq!(
            split_phrases("it is cold | it is warm | the lathe", memory),
            Err(Missing::First("it is cold | it is warm".to_owned()))
        );
        assert_eq!(
            split_phrases("it is warm | the mixer", memory),
            Err(Missing::Second("the mixer".to_owned()))
        );
    }

    #[test]
    fn a_name_is_a_whole_word() {
        assert!(named_in("tama", "tama uses it"));
        assert!(named_in("tama", "(tama) and tama's"));
        assert!(!named_in("tama", "tamara"));
        assert!(!named_in("tama", "tama2"));
        assert!(!named_in("tama", "2tama"));
        assert!(!named_in("rack", "rack_2 and track"));
        assert!(named_in("rack", "track and rack"));
        assert!(named_in("/srv/labels.db", "saves to /srv/labels.db."));
        assert!(named_in(
            "/srv/labels.db",
            "uses /srv/labels.db for reports"
        ));
    }

    #[test]
    fn a_name_that_starts_or_ends_with_a_symbol_is_not_looked_at_on_that_side() {
        let glued = ["the", "@", "acme account"].concat();
        assert!(named_in("@acme", &glued));
        assert!(named_in("c++", "c++compiler"));
        assert!(!named_in("@acme", &["the", "@", "acmey account"].concat()));
        assert!(!named_in("c++", "xc++ here"));
    }

    #[test]
    fn the_look_goes_on_after_a_place_inside_a_word() {
        assert!(named_in("tama", "tamara and tama go"));
        assert!(named_in("rack", "track, rack_2 and rack"));
        assert!(!named_in("rack", "track, rack_2 and trackrack"));
    }

    #[test]
    fn a_cable_is_read_in_five_parts_and_a_retirement_in_three_or_four() {
        let cable =
            read_cable("a | uses | b | done | one | two").map(|cable| (cable.kind, cable.phrases));
        assert_eq!(cable.ok(), Some(("uses", "one | two".to_owned())));
        for bad in [
            "a | uses | b | done",
            "a | uses | b | done |  ",
            "a | feeds | b | done | x",
            "a | uses | b | finished | x",
            "a | uses |  | done | x",
        ] {
            assert!(read_cable(bad).is_err(), "{bad}");
        }
        assert_eq!(
            read_retire("a | uses | b").map(|spec| spec.phrases).ok(),
            Some(None)
        );
        let with = read_retire("a | uses | b | done and dusted | y").map(|spec| spec.phrases);
        assert_eq!(with.ok(), Some(Some("done and dusted | y".to_owned())));
        for bad in [
            "a | uses",
            "a | uses | b |",
            "a | uses | b |  ",
            "a | uses | b | done",
            "a | uses | b | trial | x",
            "a | feeds | b",
            "a |  | b",
        ] {
            assert!(read_retire(bad).is_err(), "{bad}");
        }
    }
}
