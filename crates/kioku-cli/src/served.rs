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

/// Whether the command line reaches another machine: it starts a program that the line names, and it lasts what the other
/// machine takes.
#[must_use]
pub fn reaches_a_machine(args: &[OsString]) -> bool {
    matches!(
        crate::args::parse(args),
        Ok(Command::Nodes(NodesCommand::Peer { .. }))
    )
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
    fn only_the_crossing_with_a_machine_reaches_one() {
        let reaches = |line: &str| {
            let args: Vec<OsString> = line.split(' ').map(OsString::from).collect();
            reaches_a_machine(&args)
        };
        assert!(reaches("sync peer node-b"));
        assert!(reaches("--transport=x sync --program y peer node-b"));
        assert!(!reaches("sync status"));
        assert!(!reaches("search sync peer"));
        assert!(!reaches("help sync peer"));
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
