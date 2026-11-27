//! Reading the command line into a command.

use crate::failure::Failure;
use kioku_core::AgentKind;
use kioku_core::render::escape_line;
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
        title: String,
        body: String,
    },
    /// Show a memory.
    Show { number: i64 },
}

const WITH_VALUE: [&str; 5] = ["owner", "kind", "drawer", "path", "name"];
const FLAGS: [&str; 2] = ["personal", "version"];

/// The words and options found on the command line.
struct Parsed {
    words: Vec<String>,
    options: Vec<(String, Option<String>)>,
}

impl Parsed {
    fn allow(&self, allowed: &[&str], command: &str) -> Result<(), Failure> {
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

    fn values(&self, name: &str) -> Vec<String> {
        self.options
            .iter()
            .filter(|(found, _)| found == name)
            .filter_map(|(_, value)| value.clone())
            .collect()
    }

    fn one(&self, name: &str) -> Result<Option<String>, Failure> {
        let mut found = self.values(name);
        if found.len() > 1 {
            return Err(Failure::usage(format!(
                "the option --{name} was given twice"
            )));
        }
        Ok(found.pop())
    }

    fn required(&self, name: &str) -> Result<String, Failure> {
        self.one(name)?
            .ok_or_else(|| Failure::usage(format!("the option --{name} is required")))
    }

    fn flag(&self, name: &str) -> bool {
        self.options.iter().any(|(found, _)| found == name)
    }

    fn exactly(&self, count: usize, usage: &str) -> Result<&[String], Failure> {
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

fn admin(parsed: &Parsed) -> Result<Command, Failure> {
    let second = parsed.words.get(1).map(String::as_str);
    let third = parsed.words.get(2).map(String::as_str);
    match (second, third) {
        (Some("init"), _) => {
            parsed.allow(&["owner"], "admin init")?;
            parsed.exactly(0, "admin init")?;
            Ok(Command::Init {
                owner: parsed.required("owner")?,
            })
        }
        (Some("doctor"), _) => {
            parsed.allow(&[], "admin doctor")?;
            parsed.exactly(0, "admin doctor")?;
            Ok(Command::Doctor)
        }
        (Some("agent"), Some("list")) => {
            parsed.allow(&[], "admin agent list")?;
            parsed.exactly(0, "admin agent list")?;
            Ok(Command::AgentList)
        }
        (Some("agent"), Some("add")) => agent_add(parsed),
        (Some("drawer"), Some("list")) => {
            parsed.allow(&[], "admin drawer list")?;
            parsed.exactly(0, "admin drawer list")?;
            Ok(Command::DrawerList)
        }
        (Some("drawer"), Some("add")) => drawer_add(parsed),
        (Some("drawer"), Some("alias")) => {
            parsed.allow(&[], "admin drawer alias")?;
            let [drawer, alias] = parsed.exactly(2, "admin drawer alias <drawer> <alias>")? else {
                return Err(Failure::usage(
                    "usage: kioku admin drawer alias <drawer> <alias>",
                ));
            };
            Ok(Command::DrawerAlias {
                drawer: drawer.clone(),
                alias: alias.clone(),
            })
        }
        _ => Err(Failure::usage(
            "usage: kioku admin init | doctor | agent add|list | drawer add|alias|list",
        )),
    }
}

fn agent_add(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["kind", "personal", "drawer"], "admin agent add")?;
    let [name] = parsed.exactly(1, "admin agent add <name>")? else {
        return Err(Failure::usage("usage: kioku admin agent add <name>"));
    };
    let kind = match parsed.one("kind")?.as_deref() {
        None | Some("agent") => AgentKind::Agent,
        Some("worker") => AgentKind::Worker,
        Some(other) => {
            return Err(Failure::usage(format!(
                "unknown agent kind '{}'; use agent or worker",
                escape_line(other)
            )));
        }
    };
    Ok(Command::AgentAdd {
        name: name.clone(),
        kind,
        personal: parsed.flag("personal"),
        drawers: parsed.values("drawer"),
    })
}

fn drawer_add(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["path", "name"], "admin drawer add")?;
    let [id] = parsed.exactly(1, "admin drawer add <id>")? else {
        return Err(Failure::usage(
            "usage: kioku admin drawer add <id> --path <path>",
        ));
    };
    Ok(Command::DrawerAdd {
        id: id.clone(),
        path: parsed.required("path")?,
        name: parsed.one("name")?,
    })
}

fn save_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "kind"], "save")?;
    let [title, body] = parsed.exactly(2, "save <title> <body>")? else {
        return Err(Failure::usage(
            "usage: kioku save [--drawer <id>] --kind <kind> <title> <body>",
        ));
    };
    Ok(Command::Save {
        drawer: parsed.one("drawer")?,
        kind: parsed.one("kind")?,
        title: title.clone(),
        body: body.clone(),
    })
}

fn show_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "show")?;
    let [text] = parsed.exactly(1, "show <number>")? else {
        return Err(Failure::usage("usage: kioku show <number>"));
    };
    let digits = text.strip_prefix('#').unwrap_or(text);
    let number = digits
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| Failure::usage(format!("'{}' is not a memory number", escape_line(text))))?;
    Ok(Command::Show { number })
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
            "missing command; try `kioku --version`, `kioku save`, `kioku show` or `kioku admin`",
        )),
        Some("admin") => admin(&parsed),
        Some("save") => save_command(&parsed),
        Some("show") => show_command(&parsed),
        Some(other) => Err(Failure::usage(format!(
            "unknown command '{}'",
            escape_line(other)
        ))),
    }
}
