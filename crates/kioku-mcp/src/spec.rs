//! What the server knows of each tool besides its name: what it says of itself, its fields, its hints, and how its
//! fields turn into the words of its command.

use crate::fields::{self, Field, Kind, Values};
use std::collections::BTreeSet;

/// What a call becomes: the words of the command, the text its body reads, and the session the call gives.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// The words of the command, without the word `kioku`.
    pub args: Vec<String>,
    /// The text that a body of `-` reads.
    pub input: Option<String>,
    /// The session the call gives, already checked to be a session name.
    pub session: Option<String>,
}

/// A refusal of the server itself: the cause and the hint.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    /// The first line: what is wrong.
    pub cause: String,
    /// The second line: what to do instead.
    pub hint: String,
}

/// A tool of the server, found in the table of names by its command.
pub struct Spec {
    /// The words of the command it runs, as the table of names writes them; empty for the generic tool.
    pub command: &'static str,
    /// The title a client may show.
    pub title: &'static str,
    /// What a model reads of it.
    pub description: &'static str,
    /// Its fields.
    pub fields: &'static [Field],
    /// Whether it only reads.
    pub reads: bool,
    /// Whether a client loads it without being asked.
    pub always: bool,
    /// How its values turn into the words of its command.
    pub words: Build,
}

/// How the values of a tool turn into the words of its command: always, or with a refusal of the server.
pub enum Build {
    /// Every set of values that the fields let through makes a command.
    Plain(fn(&Values) -> Run),
    /// Some values are refused before anything runs.
    Checked(fn(&Values) -> Result<Run, Refused>),
}

impl Build {
    /// The call these values make, or the refusal of the server.
    ///
    /// # Errors
    ///
    /// The refusal of the tool, when its values cannot make a command.
    pub fn run(&self, values: &Values) -> Result<Run, Refused> {
        match self {
            Self::Plain(build) => Ok(build(values)),
            Self::Checked(build) => build(values),
        }
    }
}

/// The options of a command line, each by its name (`--limit=3` is `--limit`): the words that begin with `--` before
/// the first lone `--`. What comes after it is data.
pub fn options_of(words: &[String]) -> impl Iterator<Item = &str> {
    words
        .iter()
        .map(String::as_str)
        .take_while(|word| *word != "--")
        .filter(|word| word.starts_with("--"))
        .map(|word| word.split_once('=').map_or(word, |(name, _)| name))
}

impl Spec {
    /// The options that the fields of the tool can give its command, read from the words its own builder makes: with
    /// every field and with only the needed ones, for each value of a field of a closed list.
    #[must_use]
    pub fn options(&self) -> BTreeSet<String> {
        let most = self
            .fields
            .iter()
            .map(|field| match field.kind {
                Kind::OneOf(list) => list.len(),
                _ => 1,
            })
            .max()
            .unwrap_or(1);
        let mut found = BTreeSet::new();
        for pick in 0..most {
            for all in [true, false] {
                if let Ok(run) = self.words.run(&fields::sample(self.fields, all, pick)) {
                    found.extend(options_of(&run.args).map(str::to_owned));
                }
            }
        }
        found
    }
}

/// The words of a command, put together option by option.
pub struct Words(Vec<String>);

impl Words {
    /// The words of the command, as the table of names writes them.
    pub fn of(command: &str) -> Self {
        Self(command.split(' ').map(str::to_owned).collect())
    }

    /// Adds `--<option> <value>` when there is a value.
    #[must_use]
    pub fn value(mut self, option: &str, value: Option<&str>) -> Self {
        if let Some(value) = value {
            self.0.push(format!("--{option}"));
            self.0.push(value.to_owned());
        }
        self
    }

    /// Adds `--<option>` when `yes`.
    #[must_use]
    pub fn flag(mut self, option: &str, yes: bool) -> Self {
        if yes {
            self.0.push(format!("--{option}"));
        }
        self
    }

    /// Adds `--<option> <value>` for each value.
    #[must_use]
    pub fn each(mut self, option: &str, values: &[String]) -> Self {
        for value in values {
            self = self.value(option, Some(value));
        }
        self
    }

    /// Ends with `--` and the words that come after the options, so that none of them is read as an option.
    #[must_use]
    pub fn rest<'a>(mut self, words: impl IntoIterator<Item = &'a str>) -> Self {
        self.0.push("--".to_owned());
        self.0.extend(words.into_iter().map(str::to_owned));
        self
    }

    /// The call that runs these words with nothing on its input.
    pub fn run(self) -> Run {
        Run {
            args: self.0,
            ..Run::default()
        }
    }

    /// The call that runs these words with this text on its input.
    pub fn run_with(self, input: Option<&str>) -> Run {
        Run {
            args: self.0,
            input: input.map(str::to_owned),
            session: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_come_first_and_the_rest_after_a_double_dash() {
        let built = Words::of("session close")
            .value("drawer", Some("app"))
            .value("task", None)
            .flag("all", true)
            .flag("new", false)
            .each("thing", &["a".to_owned(), "b".to_owned()])
            .rest(["--x", "y"])
            .run();
        let words: Vec<&str> = vec![
            "session", "close", "--drawer", "app", "--all", "--thing", "a", "--thing", "b", "--",
            "--x", "y",
        ];
        assert_eq!(
            built.args,
            words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>()
        );
    }
}
