//! The words of a command, each with how it was written.

use super::commands::Command;

/// How a word was written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Quoting {
    /// No quotes at all.
    Bare,
    /// All of it between single quotes.
    Single,
    /// All of it between double quotes.
    Double,
    /// Pieces written in more than one way.
    Mixed,
}

/// One piece of a word.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Part {
    /// Text in which a `$` or a leading `~` may stand for something: unquoted text and text between double quotes.
    Open(String),
    /// Text that stands for itself: between single quotes, or after a backslash.
    Literal(String),
    /// A `$( )` or a pair of backticks: the text inside, and the commands read from it. What it gives is not known
    /// without running it.
    Substitution {
        /// The text between the delimiters.
        text: String,
        /// The commands that text holds.
        commands: Vec<Command>,
    },
}

/// A word of a command.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Word {
    /// The pieces, in order.
    pub(crate) parts: Vec<Part>,
    /// How the word was written.
    pub(crate) quoting: Quoting,
}

impl Word {
    /// A word of unquoted text, for tests and for building values.
    #[cfg(test)]
    pub(crate) fn bare(text: &str) -> Self {
        Self {
            parts: vec![Part::Open(text.to_owned())],
            quoting: Quoting::Bare,
        }
    }

    /// The word `~`, which `cd` with nothing after it stands for.
    pub(super) fn tilde() -> Self {
        Self {
            parts: vec![Part::Open("~".to_owned())],
            quoting: Quoting::Bare,
        }
    }

    /// Whether a substitution is part of the word.
    pub(crate) fn has_substitution(&self) -> bool {
        self.parts
            .iter()
            .any(|part| matches!(part, Part::Substitution { .. }))
    }

    /// The commands of every substitution of the word, in order.
    pub(crate) fn substitutions(&self) -> impl Iterator<Item = &[Command]> {
        self.parts.iter().filter_map(|part| match part {
            Part::Substitution { commands, .. } => Some(commands.as_slice()),
            _ => None,
        })
    }

    /// The text of the word as written, without quotes, when no substitution is part of it. A `$` stays as it is.
    pub(crate) fn text(&self) -> Option<String> {
        let mut text = String::new();
        for part in &self.parts {
            match part {
                Part::Open(piece) | Part::Literal(piece) => text.push_str(piece),
                Part::Substitution { .. } => return None,
            }
        }
        Some(text)
    }

    /// Whether any of it is quoted or escaped.
    pub(crate) fn is_quoted(&self) -> bool {
        self.quoting != Quoting::Bare || self.parts.iter().any(|p| matches!(p, Part::Literal(_)))
    }

    /// The name and the value when the word is an assignment, `NAME=value`.
    pub(crate) fn assignment(&self) -> Option<(String, Word)> {
        let Some(Part::Open(first)) = self.parts.first() else {
            return None;
        };
        let (name, rest) = first.split_once('=')?;
        let mut chars = name.chars();
        let starts = chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        if !starts || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        let mut parts = vec![Part::Open(rest.to_owned())];
        parts.extend(self.parts.iter().skip(1).cloned());
        Some((
            name.to_owned(),
            Word {
                parts,
                quoting: self.quoting,
            },
        ))
    }
}

/// Builds a word piece by piece while it is read.
#[derive(Default)]
pub(super) struct Builder {
    parts: Vec<Part>,
    bare: bool,
    single: bool,
    double: bool,
}

impl Builder {
    /// A character written with no quotes.
    pub(super) fn bare(&mut self, c: char) {
        self.bare = true;
        self.open(c);
    }

    /// A character written between double quotes.
    pub(super) fn double(&mut self, c: char) {
        self.double = true;
        self.open(c);
    }

    /// Notes that the word has double quotes, even if nothing is inside them.
    pub(super) fn marks_double(&mut self) {
        self.double = true;
    }

    /// A character that stands for itself, after a backslash.
    pub(super) fn escaped(&mut self, c: char) {
        self.bare = true;
        self.parts.push(Part::Literal(c.to_string()));
    }

    /// A character that stands for itself, between double quotes after a backslash.
    pub(super) fn escaped_in_double(&mut self, c: char) {
        self.double = true;
        self.parts.push(Part::Literal(c.to_string()));
    }

    /// The text between single quotes.
    pub(super) fn single(&mut self, text: String) {
        self.single = true;
        self.parts.push(Part::Literal(text));
    }

    /// A substitution, written with no quotes or between double quotes.
    pub(super) fn substitution(&mut self, in_double: bool, text: String, commands: Vec<Command>) {
        if in_double {
            self.double = true;
        } else {
            self.bare = true;
        }
        self.parts.push(Part::Substitution { text, commands });
    }

    fn open(&mut self, c: char) {
        if let Some(Part::Open(text)) = self.parts.last_mut() {
            text.push(c);
        } else {
            self.parts.push(Part::Open(c.to_string()));
        }
    }

    /// The word that was built.
    pub(super) fn finish(self) -> Word {
        let kinds = [self.bare, self.single, self.double];
        let used = kinds.iter().filter(|kind| **kind).count();
        let quoting = match (used, self.single, self.double) {
            (1, true, _) => Quoting::Single,
            (1, _, true) => Quoting::Double,
            (0 | 1, _, _) => Quoting::Bare,
            _ => Quoting::Mixed,
        };
        Word {
            parts: self.parts,
            quoting,
        }
    }
}
