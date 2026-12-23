//! What the server for assistants needs of the terminal library besides `run`: running a command in the session that a
//! call gives, or in the session the server made for itself when nobody gives one.

use crate::args::Command;
use crate::nodes_args::NodesCommand;
use crate::session::{Call, declared_session, within};
use std::ffi::OsString;
use std::io::{Read, Write};

/// Whether a text has the shape of a session name: 1 to 128 letters, digits, `-` and `_`.
#[must_use]
pub fn is_session_name(text: &str) -> bool {
    kioku_core::task_session::is_session(text)
}

/// Why a command line is run by the person in a terminal and not by an assistant through the server.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OfThePerson {
    /// It opens or rules a house, or writes the settings of the tools: `admin` and `setup`.
    House,
    /// It reaches another machine: it starts a program that the line names, and it lasts what the other machine takes.
    Machine,
    /// It reads or writes a file that the line names, anywhere in the disk.
    File,
}

/// Whether the command line is one that only the person runs, and why. The lists of agents and of drawers are not: they
/// write nothing and the house asks for its owner.
#[must_use]
pub fn of_the_person(args: &[OsString]) -> Option<OfThePerson> {
    match crate::args::parse(args) {
        Ok(Command::Help { .. } | Command::AgentList | Command::DrawerList) => return None,
        Ok(Command::Nodes(NodesCommand::Peer { .. })) => return Some(OfThePerson::Machine),
        Ok(
            Command::Import(_)
            | Command::Nodes(
                NodesCommand::Export { out: Some(_), .. } | NodesCommand::Import { path: Some(_) },
            ),
        ) => return Some(OfThePerson::File),
        _ => {}
    }
    // By its first word, so that a new command of `admin` is refused without naming it here.
    let parsed = crate::parsed::scan(args).ok()?;
    let first = parsed.words.first()?;
    matches!(first.as_str(), "admin" | "setup").then_some(OfThePerson::House)
}

/// The session a command of the server runs in: the one the call gives; else none of its own when the environment, the
/// pointer of the process or Claude Code give one (the terminal library finds it); else the one the server made.
fn chosen(given: Option<&str>, found: bool, own: &str) -> Option<String> {
    match given {
        Some(session) => Some(session.to_owned()),
        None if found => None,
        None => Some(own.to_owned()),
    }
}

/// Runs the command line as `run` does, in the session `given` when there is one and else in `own` when nothing else
/// gives a session. `given` and `own` are session names, checked before.
pub fn run_served(
    sessions: (Option<&str>, &str),
    args: &[OsString],
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let (given, own) = sessions;
    let found = given.is_none() && declared_session().is_some();
    let call = Call {
        dir: None,
        session: chosen(given, found, own),
    };
    within(call, || crate::run(args, input, out, err))
}

#[cfg(test)]
mod tests {
    use super::*;

    // wherever the options are, and not a search of the same words.
    #[test]
    fn what_is_of_the_person_is_told_wherever_its_options_are() {
        let why = |line: &str| {
            let args: Vec<OsString> = line.split(' ').map(OsString::from).collect();
            of_the_person(&args)
        };
        for (line, reason) in [
            ("sync peer node-b", OfThePerson::Machine),
            (
                "--transport=x sync --program y peer node-b",
                OfThePerson::Machine,
            ),
            ("admin init --owner bo", OfThePerson::House),
            ("--owner bo admin init", OfThePerson::House),
            ("-- admin init", OfThePerson::House),
            ("admin", OfThePerson::House),
            ("admin doctor", OfThePerson::House),
            ("admin agent list extra", OfThePerson::House),
            ("setup --list", OfThePerson::House),
            ("import all.json --yes", OfThePerson::File),
            ("--out=x sync export", OfThePerson::File),
            ("sync import --in x", OfThePerson::File),
        ] {
            assert_eq!(why(line), Some(reason), "{line}");
        }
        for line in [
            "sync status",
            "sync export",
            "sync import",
            "admin agent list",
            "admin drawer list",
            "search sync peer",
            "search admin setup",
            "jot import",
            "help sync peer",
            "help admin init",
            "admin init --help",
        ] {
            assert_eq!(why(line), None, "{line}");
        }
    }

    #[test]
    fn the_call_wins_then_what_is_found_then_the_own_session() {
        assert_eq!(chosen(Some("a"), true, "own"), Some("a".to_owned()));
        assert_eq!(chosen(Some("a"), false, "own"), Some("a".to_owned()));
        assert_eq!(chosen(None, true, "own"), None);
        assert_eq!(chosen(None, false, "own"), Some("own".to_owned()));
        assert!(is_session_name("mcp-1a_b"));
        assert!(!is_session_name("no es/una"));
        assert!(!is_session_name(""));
    }
}
