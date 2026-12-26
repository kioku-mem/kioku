//! The words and options found on a command line.

use crate::failure::Failure;
use crate::hash_hint::{option_example, with_hint};
use crate::way;
use kioku_core::render::escape_line;
use kioku_core::search;
use lexopt::{Arg, Parser, ValueExt};
use std::ffi::OsString;

pub(crate) const WITH_VALUE: [&str; 45] = [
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
    "thing",
    "cable",
    "retire",
    "into",
    "since",
    "max-records",
    "out",
    "in",
    "transport",
    "program",
];
pub(crate) const FLAGS: [&str; 39] = [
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
    "here",
    "all-cables",
    "saved",
    "parents",
    "adopt",
    "to-home",
    "archived",
    "apply",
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
                        "--limit must be a whole number from 1 to {} (got '{}')",
                        search::MAX_LIMIT,
                        escape_line(&text)
                    ))
                }),
        }
    }

    /// The `N` words that follow the words of the command, `command`; with more or fewer, its usage.
    pub(crate) fn exactly<const N: usize>(&self, command: &str) -> Result<&[String; N], Failure> {
        let rest = self
            .words
            .get(command.split(' ').count()..)
            .unwrap_or_default();
        rest.try_into()
            .map_err(|_| Failure::usage(crate::help::usage(command)))
    }
}

/// The name, without dashes, of an option that the reader knows and that takes a value.
fn valued_option(option: &str) -> Option<&str> {
    option
        .strip_prefix("--")
        .filter(|name| WITH_VALUE.contains(name) || matches!(*name, "area" | "agent"))
}

/// The name, without dashes, of an option that the reader knows and that takes no value.
fn plain_option(option: &str) -> Option<&str> {
    option
        .strip_prefix("--")
        .filter(|name| FLAGS.contains(name))
}

fn lexopt_failure(error: &lexopt::Error) -> Failure {
    let line = Failure::usage(escape_line(&error.to_string()));
    match error {
        lexopt::Error::NonUnicodeValue(_) => {
            Failure::usage("an argument is not valid UTF-8; every argument must be UTF-8 text")
        }
        lexopt::Error::MissingValue { option } => {
            let named = option.as_deref().and_then(valued_option);
            let failure = way::missing_value(line, named);
            match option.as_deref().and_then(option_example) {
                Some(example) => with_hint(&failure, &example),
                None => failure,
            }
        }
        lexopt::Error::UnexpectedValue { option, .. } => {
            way::extra_value(line, plain_option(option))
        }
        _ => line,
    }
}

/// Whether the words so far are `admin` and `command`.
fn is_admin(words: &[String], command: &str) -> bool {
    matches!(words, [first, second, ..] if first == "admin" && second == command)
}

/// Whether the option is one that only `hook`, `admin hookup`, `admin install`, `admin uninstall` and `admin sync` know,
/// given the words so far: `--agent` is of the first three, `--only` of the last three, `--home` of `hook` and
/// `admin install`, and `--claude-dir`, `--mode`, `--agent-for`, `--package` and `--answer` are of `admin install`.
fn is_installer_option(name: &str, words: &[String]) -> bool {
    let hook = words.first().is_some_and(|word| word == "hook");
    match name {
        "agent" => hook || is_admin(words, "hookup") || is_admin(words, "install"),
        "only" => {
            is_admin(words, "install") || is_admin(words, "uninstall") || is_admin(words, "sync")
        }
        "home" => hook || is_admin(words, "install"),
        "claude-dir" | "mode" | "agent-for" | "package" | "answer" => is_admin(words, "install"),
        _ => false,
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
            Arg::Long(name) if crate::setup_args::is_way(name, &parsed.words) => {
                parsed.options.push((name.to_owned(), None));
            }
            Arg::Long(name)
                if WITH_VALUE.contains(&name)
                    || (name == "area"
                        && parsed.words.first().map(String::as_str) == Some("open"))
                    || (name == "new"
                        && parsed.words.first().map(String::as_str) == Some("save"))
                    || is_installer_option(name, &parsed.words) =>
            {
                let name = name.to_owned();
                let value = parser.value().and_then(ValueExt::string).map_err(|e| {
                    if name == "new" {
                        crate::save_args::no_ticket()
                    } else {
                        lexopt_failure(&e)
                    }
                })?;
                parsed.options.push((name, Some(value)));
            }
            Arg::Long(name) if FLAGS.contains(&name) => {
                parsed.options.push((name.to_owned(), None));
            }
            Arg::Long(name) => {
                return Err(way::unknown_option(Failure::usage(format!(
                    "unknown option --{}",
                    escape_line(name)
                ))));
            }
            Arg::Short(letter) => {
                return Err(way::unknown_option(Failure::usage(format!(
                    "unknown option -{}",
                    escape_line(&letter.to_string())
                ))));
            }
            Arg::Value(value) => parsed
                .words
                .push(value.string().map_err(|e| lexopt_failure(&e))?),
        }
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(words: &[&str]) -> Option<Failure> {
        let args: Vec<OsString> = words.iter().map(OsString::from).collect();
        scan(&args).err()
    }

    fn hints(failure: &Failure) -> Vec<&str> {
        failure.message.lines().skip(1).collect()
    }

    // every option that takes a value, put last, says how to give it and keeps the line it always had.
    #[test]
    fn every_option_with_a_value_says_how_to_give_it() {
        for name in WITH_VALUE {
            let flag = format!("--{name}");
            let Some(failure) = refused(&[&flag]) else {
                panic!("--{name} was accepted without its value");
            };
            let first = format!("missing argument for option '--{name}'");
            assert_eq!(failure.message.lines().next(), Some(first.as_str()));
            assert_eq!(failure.code, crate::failure::USAGE);
            assert!(
                hints(&failure).iter().any(|line| line.starts_with("hint: ")
                    && line.contains(&format!("--{name} <value>"))),
                "{failure:?}"
            );
        }
        let Some(area) = refused(&["open", "--area"]) else {
            panic!("--area was accepted without its value in open");
        };
        assert!(area.message.contains("--area <value>"), "{area:?}");
    }

    // every option that takes no value says so when it gets one, without the equals sign and without the value.
    #[test]
    fn every_option_without_a_value_says_it_takes_none() {
        for name in FLAGS {
            if name == "area" {
                continue;
            }
            let stuck = format!("--{name}=zzvalue");
            let Some(failure) = refused(&[&stuck]) else {
                panic!("--{name} took a value");
            };
            let first = format!("unexpected argument for option '--{name}': \"zzvalue\"");
            assert_eq!(failure.message.lines().next(), Some(first.as_str()));
            let text = hints(&failure).join("\n");
            assert!(text.contains(&format!("--{name}")), "{failure:?}");
            assert!(!text.contains(&format!("--{name}=")), "{failure:?}");
            assert!(!text.contains("zzvalue"), "{failure:?}");
        }
    }

    // the lists do not overlap, so that an option is only ever one of the two.
    #[test]
    fn no_option_is_in_both_lists() {
        for name in WITH_VALUE {
            assert!(!FLAGS.contains(&name), "{name}");
        }
    }

    // the way names an option only when the reader knows it: what comes from the line of a caller is not repeated.
    #[test]
    fn the_way_names_only_an_option_the_reader_knows() {
        assert_eq!(valued_option("--drawer"), Some("drawer"));
        assert_eq!(valued_option("--bogus"), None);
        assert_eq!(valued_option("-x"), None);
        assert_eq!(valued_option("--all"), None);
        assert_eq!(plain_option("--all"), Some("all"));
        assert_eq!(plain_option("--bogus"), None);
        assert_eq!(plain_option("--drawer"), None);
        let missing = lexopt_failure(&lexopt::Error::MissingValue {
            option: Some("--zzz".to_owned()),
        });
        assert!(!missing.message.contains("zzz\n"), "{missing:?}");
        assert!(!hints(&missing).join("\n").contains("zzz"), "{missing:?}");
        let unnamed = lexopt_failure(&lexopt::Error::MissingValue { option: None });
        assert_eq!(unnamed.code, crate::failure::USAGE);
        assert!(!hints(&unnamed).is_empty(), "{unnamed:?}");
        let extra = lexopt_failure(&lexopt::Error::UnexpectedValue {
            option: "--zzz".to_owned(),
            value: OsString::from("v"),
        });
        assert!(!hints(&extra).join("\n").contains("zzz"), "{extra:?}");
        assert!(!hints(&extra).is_empty(), "{extra:?}");
    }

    // an unknown option gets the way, long or short, with the first line as it was.
    #[test]
    fn an_unknown_option_keeps_its_line_and_gains_the_way() {
        for (word, first) in [
            ("--bogus", "unknown option --bogus"),
            ("-x", "unknown option -x"),
            ("-abc", "unknown option -a"),
            ("--bogus=1", "unknown option --bogus"),
        ] {
            let Some(failure) = refused(&[word]) else {
                panic!("{word} was accepted");
            };
            assert_eq!(failure.message.lines().next(), Some(first));
            assert_eq!(hints(&failure).len(), 2, "{failure:?}");
        }
    }
}
