//! Reading the command line into a command.

use crate::admin_args;
use crate::failure::Failure;
use crate::memory_args;
use kioku_core::AgentKind;
use kioku_core::render::escape_line;
use kioku_core::search;
use lexopt::{Arg, Parser, ValueExt};
use std::ffi::OsString;

/// What the person asked for.
#[derive(Debug, Eq, PartialEq)]
pub enum Command {
    /// Print the version.
    Version,
    /// Open a new house.
    Init { owner: String },
    /// Register an agent.
    AgentAdd {
        name: String,
        kind: AgentKind,
        personal: bool,
        drawers: Vec<String>,
    },
    /// List the agents.
    AgentList,
    /// Add a drawer.
    DrawerAdd {
        id: String,
        path: String,
        name: Option<String>,
    },
    /// Give a drawer an alias.
    DrawerAlias { drawer: String, alias: String },
    /// List the drawers.
    DrawerList,
    /// Report the settings of the connection.
    Doctor,
    /// Save a loose memory.
    Save {
        drawer: Option<String>,
        kind: Option<String>,
        origin: Option<String>,
        title: String,
        body: String,
    },
    /// Show a memory.
    Show { number: i64 },
    /// Replace memories with a new one.
    Supersede {
        numbers: Vec<i64>,
        kind: Option<String>,
        reason: String,
        title: String,
        body: String,
    },
    /// Copy the memory of another agent to the caller.
    Adopt { number: i64 },
    /// Join two memories with "see also".
    Link { first: i64, second: i64 },
    /// Show the replacements around a memory.
    History { number: i64 },
    /// Say in one line whether the memory works.
    Health,
    /// Leave a jot.
    Jot {
        drawer: Option<String>,
        text: String,
    },
    /// Search the memories by words.
    Search {
        drawer: Option<String>,
        all: bool,
        limit: usize,
        words: Vec<String>,
    },
    /// Say or change the splitter of the search index.
    Tokenizer { value: Option<String> },
}

const WITH_VALUE: [&str; 9] = [
    "owner", "kind", "drawer", "path", "name", "limit", "origin", "merge", "reason",
];
const FLAGS: [&str; 3] = ["personal", "version", "all"];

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
        other => Failure::usage(escape_line(&other.to_string())),
    }
}

fn scan(args: &[OsString]) -> Result<Parsed, Failure> {
    let mut parser = Parser::from_args(args.iter().cloned());
    let mut parsed = Parsed {
        words: Vec::new(),
        options: Vec::new(),
    };
    while let Some(arg) = parser.next().map_err(|e| lexopt_failure(&e))? {
        match arg {
            Arg::Long(name) if WITH_VALUE.contains(&name) => {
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

fn save_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "kind", "origin"], "save")?;
    let [title, body] = parsed.exactly(2, "save <title> <body>")? else {
        return Err(Failure::usage(
            "usage: kioku save [--drawer <id>] --kind <kind> <title> <body>",
        ));
    };
    Ok(Command::Save {
        drawer: parsed.one("drawer")?,
        kind: parsed.one("kind")?,
        origin: parsed.one("origin")?,
        title: title.clone(),
        body: body.clone(),
    })
}

fn show_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "show")?;
    let [text] = parsed.exactly(1, "show <number>")? else {
        return Err(Failure::usage("usage: kioku show <number>"));
    };
    Ok(Command::Show {
        number: memory_args::number(text)?,
    })
}

fn search_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "all", "limit"], "search")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to search one drawer or --all to search every drawer, not both",
        ));
    }
    let limit = match parsed.one("limit")? {
        None => search::DEFAULT_LIMIT,
        Some(text) => text
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=search::MAX_LIMIT).contains(n))
            .ok_or_else(|| {
                Failure::usage(format!(
                    "--limit must be a whole number from 1 to {}",
                    search::MAX_LIMIT
                ))
            })?,
    };
    Ok(Command::Search {
        drawer,
        all,
        limit,
        words: parsed.words.get(1..).unwrap_or_default().to_vec(),
    })
}

/// Reads the command line (without the program name) into a command.
///
/// # Errors
/// Returns a usage failure when the command line is not understood.
pub fn parse(args: &[OsString]) -> Result<Command, Failure> {
    let parsed = scan(args)?;
    let first = parsed.words.first().map(String::as_str);
    match first {
        None if parsed.flag("version") && parsed.options.len() == 1 => Ok(Command::Version),
        None => Err(Failure::usage(
            "missing command; try `kioku --version`, `kioku save`, `kioku show`, `kioku search`, `kioku jot`, `kioku health` or `kioku admin`",
        )),
        Some("admin") => admin_args::admin(&parsed),
        Some("save") => save_command(&parsed),
        Some("show") => show_command(&parsed),
        Some("supersede") => memory_args::supersede(&parsed),
        Some("adopt") => memory_args::adopt(&parsed),
        Some("link") => memory_args::link(&parsed),
        Some("history") => memory_args::history(&parsed),
        Some("jot") => memory_args::jot(&parsed),
        Some("health") => memory_args::health(&parsed),
        Some("search") => search_command(&parsed),
        Some(other) => Err(Failure::usage(format!(
            "unknown command '{}'",
            escape_line(other)
        ))),
    }
}
