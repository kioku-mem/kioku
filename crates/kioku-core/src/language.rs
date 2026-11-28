//! The language of the house: a setting that the owner makes and that decides what a word is when two texts are
//! compared. The program carries no language of its own; with the setting `none` a word is the whole word.

use crate::connection::Store;
use crate::error::{Error, Result};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// A language the program has the rules of.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    /// No language: a word is the whole word, in lowercase and without the marks of Latin letters.
    None,
    /// Spanish: a word is its stem, and the empty words of the language do not count.
    Spanish,
    /// English: a word is its stem, and the empty words of the language do not count.
    English,
}

impl Language {
    /// Every language, in the order they are listed to people.
    pub const ALL: [Language; 3] = [Self::Spanish, Self::English, Self::None];

    /// The word stored in the database and shown to people.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Spanish => "spanish",
            Self::English => "english",
        }
    }

    /// Reads a language from its word: lowercase and exact.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|found| found.as_str() == text)
    }

    /// The list of languages, ready to show in a message.
    #[must_use]
    pub fn list() -> String {
        format!(
            "{}, {} or {}",
            Self::Spanish.as_str(),
            Self::English.as_str(),
            Self::None.as_str()
        )
    }
}

fn stored(conn: &Connection) -> Result<String> {
    let found: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'language'", [], |row| {
            row.get(0)
        })
        .optional()?;
    found.ok_or_else(|| {
        Error::Storage(
            "the language of this house is not set; set it with `kioku admin language`".to_owned(),
        )
    })
}

/// The language of the house, as the doors use it.
///
/// # Errors
/// Returns a refusal that names `kioku admin language` when the setting is a word that this program does not know:
/// the program does not guess a language.
pub(crate) fn current(conn: &Connection) -> Result<Language> {
    let text = stored(conn)?;
    Language::parse(&text).ok_or_else(|| {
        Error::Refused(format!(
            "the language of this house is set to '{text}', which this program does not know; the owner sets it with `kioku admin language` to {}",
            Language::list()
        ))
    })
}

impl Store {
    /// The language setting as it is stored: a word of lowercase letters, which may be one this program does not
    /// know when it was written by hand.
    ///
    /// # Errors
    /// Returns an error when the setting cannot be read.
    pub fn language_setting(&self) -> Result<String> {
        stored(&self.conn)
    }

    /// Sets the language of the house and returns what it was. Nothing that is stored changes and no event is
    /// written. The owner check is the caller's.
    ///
    /// # Errors
    /// Returns an error when the setting cannot be written.
    pub fn set_language(&mut self, language: Language) -> Result<String> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let was = stored(&tx)?;
        tx.execute(
            "UPDATE meta SET value = ?1 WHERE key = 'language'",
            [language.as_str()],
        )?;
        tx.commit()?;
        Ok(was)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_read_from_its_lowercase_word_and_nothing_else() {
        assert_eq!(Language::parse("none"), Some(Language::None));
        assert_eq!(Language::parse("spanish"), Some(Language::Spanish));
        assert_eq!(Language::parse("english"), Some(Language::English));
        for other in ["", "Spanish", "ENGLISH", "none ", " none", "klingon", "es"] {
            assert_eq!(Language::parse(other), None, "{other}");
        }
    }

    #[test]
    fn the_list_names_the_three_words() {
        assert_eq!(Language::list(), "spanish, english or none");
        for language in Language::ALL {
            assert!(Language::list().contains(language.as_str()));
        }
    }
}
