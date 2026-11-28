//! The words and options found on a command line.

use crate::failure::Failure;
use crate::hash_hint::{option_example, with_hint};
use kioku_core::render::escape_line;
use kioku_core::search;
use lexopt::{Arg, Parser, ValueExt};
use std::ffi::OsString;

const WITH_VALUE: [&str; 35] = [
    "owner",
    "kind",
    "drawer",
    "path",
    "name",
    "limit",
    "origin",
    "merge",
    "reason",
    "parent",
    "why",
    "note",
    "proof",
    "children-to",
    "by",
    "task",
    "title",
    "description",
    "for",
    "alias",
    "idea",
    "days",
    "done-when",
    "missing",
    "decision",
    "also",
    "keep",
    "to",
    "after",
    "drop-after",
    "from",
    "ok",
    "against",
    "undo",
    "folder",
];
const FLAGS: [&str; 31] = [
    "personal",
    "version",
    "all",
    "debt",
    "new",
    "done",
    "abandoned",
    "close-children",
    "open",
    "active",
    "parked",
    "closed",
    "no-name",
    "drawers",
    "ideas",
    "today",
    "no-mark",
    "clear",
    "no-decision",
    "old-decision",
    "for-owner",
    "no-live-children",
    "stale-decision",
    "keep-all",
    "ready",
    "relay",
    "area",
    "areas",
    "tasks",
    "yes",
    "remove",
];

/// The words and options found on the command line.
pub(crate) struct Parsed {
    pub(crate) words: Vec<String>,
    pub(crate) options: Vec<(String, Option<String>)>,
}

impl Parsed {
    pub(crate) fn allow(&self, allowed: &[&str], command: &str) -> Result<(), Failure> {
        match self
            .options
            .iter()
            .find(|(name, _)| !allowed.contains(&name.as_str()))
        {
            Some((name, _)) => Err(Failure::usage(format!(
                "the option --{name} does not apply to `kioku {command}`"
            ))),
            None => Ok(()),
        }
    }

    pub(crate) fn values(&self, name: &str) -> Vec<String> {
        self.options
            .iter()
            .filter(|(found, _)| found == name)
            .filter_map(|(_, value)| value.clone())
            .collect()
    }

    pub(crate) fn one(&self, name: &str) -> Result<Option<String>, Failure> {
        let mut found = self.values(name);
        if found.len() > 1 {
            return Err(Failure::usage(format!(
                "the option --{name} was given twice"
            )));
        }
        Ok(found.pop())
    }

    pub(crate) fn required(&self, name: &str) -> Result<String, Failure> {
        self.one(name)?
            .ok_or_else(|| Failure::usage(format!("the option --{name} is required")))
    }

    pub(crate) fn flag(&self, name: &str) -> bool {
        self.options.iter().any(|(found, _)| found == name)
    }

    pub(crate) fn limit(&self, default: usize) -> Result<usize, Failure> {
        match self.one("limit")? {
            None => Ok(default),
            Some(text) => text
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=search::MAX_LIMIT).contains(n))
                .ok_or_else(|| {
                    Failure::usage(format!(
                        "--limit must be a whole number from 1 to {}",
                        search::MAX_LIMIT
                    ))
                }),
        }
    }

    pub(crate) fn exactly(&self, count: usize, usage: &str) -> Result<&[String], Failure> {
        let rest = self.words.get(leading_words(usage)..).unwrap_or_default();
        if rest.len() == count {
            Ok(rest)
        } else {
            Err(Failure::usage(format!("usage: kioku {usage}")))
        }
    }
}

fn leading_words(usage: &str) -> usize {
    usage
        .split(' ')
        .take_while(|word| !word.starts_with('<') && !word.starts_with('['))
        .count()
}

fn lexopt_failure(error: &lexopt::Error) -> Failure {
    match error {
        lexopt::Error::NonUnicodeValue(_) => {
            Failure::usage("an argument is not valid UTF-8; every argument must be UTF-8 text")
        }
        lexopt::Error::MissingValue {
            option: Some(option),
        } if option_example(option).is_some() => with_hint(
            &Failure::usage(escape_line(&error.to_string())),
            &option_example(option).unwrap_or_default(),
        ),
        other => Failure::usage(escape_line(&other.to_string())),
    }
}

pub(crate) fn scan(args: &[OsString]) -> Result<Parsed, Failure> {
    let mut parser = Parser::from_args(args.iter().cloned());
    let mut parsed = Parsed {
        words: Vec::new(),
        options: Vec::new(),
    };
    while let Some(arg) = parser.next().map_err(|e| lexopt_failure(&e))? {
        match arg {
            Arg::Long(name)
                if WITH_VALUE.contains(&name)
                    || (name == "area"
                        && parsed.words.first().map(String::as_str) == Some("open")) =>
            {
                let name = name.to_owned();
                let value = parser
                    .value()
                    .and_then(ValueExt::string)
                    .map_err(|e| lexopt_failure(&e))?;
                parsed.options.push((name, Some(value)));
            }
            Arg::Long(name) if FLAGS.contains(&name) => {
                parsed.options.push((name.to_owned(), None));
            }
            Arg::Long(name) => {
                return Err(Failure::usage(format!(
                    "unknown option --{}",
                    escape_line(name)
                )));
            }
            Arg::Short(letter) => {
                return Err(Failure::usage(format!(
                    "unknown option -{}",
                    escape_line(&letter.to_string())
                )));
            }
            Arg::Value(value) => parsed
                .words
                .push(value.string().map_err(|e| lexopt_failure(&e))?),
        }
    }
    Ok(parsed)
}
