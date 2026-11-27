//! The list of private terms and how it matches text.

/// A parsed list of private terms.
#[derive(Debug, Default)]
pub struct Terms {
    terms: Vec<(usize, String)>,
    groups: Vec<(usize, Vec<String>)>,
}

/// Where the text being matched comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// File contents and messages: an underscore is part of a word.
    Content,
    /// File names: an underscore separates words.
    Name,
}

/// What matched: the line of the list, counting from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// A single term.
    Term(usize),
    /// Two or more distinct words of one group.
    Group(usize),
}

impl Terms {
    /// Reads the list: one term per line, `#` lines and blank lines ignored, `group: a b c` for a group.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut list = Self::default();
        for (index, raw) in text.lines().enumerate() {
            let number = index.saturating_add(1);
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("group:") {
                let mut words: Vec<String> =
                    rest.split_whitespace().map(str::to_lowercase).collect();
                words.sort();
                words.dedup();
                if !words.is_empty() {
                    list.groups.push((number, words));
                }
            } else {
                list.terms.push((number, line.to_lowercase()));
            }
        }
        list
    }

    /// Finds the terms and groups present in `text`.
    #[must_use]
    pub fn find(&self, text: &str, mode: Mode) -> Vec<Hit> {
        let lower = text.to_lowercase();
        let mut hits = Vec::new();
        for (number, term) in &self.terms {
            if contains_word(&lower, term, mode) {
                hits.push(Hit::Term(*number));
            }
        }
        for (number, words) in &self.groups {
            let present = words
                .iter()
                .filter(|word| contains_word(&lower, word, mode))
                .count();
            if present >= 2 {
                hits.push(Hit::Group(*number));
            }
        }
        hits
    }
}

fn is_word_char(c: char, mode: Mode) -> bool {
    c.is_alphanumeric() || (c == '_' && mode == Mode::Content)
}

/// Whether `needle` occurs in `hay` with no word character glued to a word-like edge.
fn contains_word(hay: &str, needle: &str, mode: Mode) -> bool {
    let starts_word = needle.chars().next().is_some_and(|c| is_word_char(c, mode));
    let ends_word = needle
        .chars()
        .next_back()
        .is_some_and(|c| is_word_char(c, mode));
    if needle.is_empty() {
        return false;
    }
    hay.match_indices(needle).any(|(start, found)| {
        let before = hay.get(..start).and_then(|s| s.chars().next_back());
        let after = hay
            .get(start.saturating_add(found.len())..)
            .and_then(|s| s.chars().next());
        let before_ok = !starts_word || before.is_none_or(|c| !is_word_char(c, mode));
        let after_ok = !ends_word || after.is_none_or(|c| !is_word_char(c, mode));
        before_ok && after_ok
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str =
        "# comment\n\nzorblax\nfoo-bar baz\ngroup: alpha beta gamma\ngroup: lonely\n";

    fn hits(text: &str, mode: Mode) -> Vec<Hit> {
        Terms::parse(LIST).find(text, mode)
    }

    #[test]
    fn comments_and_blank_lines_do_not_count() {
        assert_eq!(hits("comment", Mode::Content), vec![]);
        assert_eq!(hits("zorblax", Mode::Content), vec![Hit::Term(3)]);
    }

    #[test]
    fn a_term_matches_as_a_whole_word_ignoring_case() {
        assert_eq!(
            hits("built on a ZorBlax box", Mode::Content),
            vec![Hit::Term(3)]
        );
        assert_eq!(hits("(zorblax).", Mode::Content), vec![Hit::Term(3)]);
        assert_eq!(hits("zorblaxes", Mode::Content), vec![]);
        assert_eq!(hits("myzorblax", Mode::Content), vec![]);
        assert_eq!(hits("zorblax_name", Mode::Content), vec![]);
    }

    #[test]
    fn a_term_with_a_space_or_hyphen_matches_as_a_phrase() {
        assert_eq!(
            hits("see foo-bar baz here", Mode::Content),
            vec![Hit::Term(4)]
        );
        assert_eq!(hits("foo-bar", Mode::Content), vec![]);
    }

    #[test]
    fn a_group_needs_two_distinct_words() {
        assert_eq!(hits("only alpha here", Mode::Content), vec![]);
        assert_eq!(hits("alpha alpha", Mode::Content), vec![]);
        assert_eq!(hits("alpha and Beta", Mode::Content), vec![Hit::Group(5)]);
        assert_eq!(hits("gamma beta alpha", Mode::Content), vec![Hit::Group(5)]);
        assert_eq!(hits("alphabet beta", Mode::Content), vec![]);
        assert_eq!(hits("lonely lonely", Mode::Content), vec![]);
    }

    #[test]
    fn in_a_file_name_an_underscore_separates_words() {
        assert_eq!(hits("my_zorblax.rs", Mode::Name), vec![Hit::Term(3)]);
        assert_eq!(hits("my_zorblax.rs", Mode::Content), vec![]);
        assert_eq!(hits("zorblax-notes.txt", Mode::Name), vec![Hit::Term(3)]);
    }
}
