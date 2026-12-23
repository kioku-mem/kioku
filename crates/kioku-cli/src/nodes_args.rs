//! Reading `kioku sync` from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::tool_line;

/// How the other machine is reached when nothing else is said. A machine that does not answer, or stops doing it halfway, ends
/// the command; ssh still asks the person in the terminal for what it needs.
const TRANSPORT: &str = "ssh -o ConnectTimeout=15 -o ServerAliveInterval=15";
/// How kioku is called in the other machine when nothing else is said.
const PROGRAM: &str = "kioku";

/// What the person asked for about the other nodes.
#[derive(Debug, Eq, PartialEq)]
pub enum NodesCommand {
    /// Say how this node stands with the others.
    Status,
    /// Write a package.
    Export {
        since: Option<String>,
        out: Option<String>,
    },
    /// Bring a package, from a file or from the standard input.
    Import { path: Option<String> },
    /// Cross both ways with another node.
    Peer {
        remote: String,
        transport: Vec<String>,
        program: String,
    },
    /// Close a dispute leaving it as it is.
    Settle { dispute: String },
    /// Give this house a new id of node.
    NewNode,
}

/// The words of the command that reaches the other machine.
fn transport(given: Option<String>) -> Result<Vec<String>, Failure> {
    let line = given.unwrap_or_else(|| TRANSPORT.to_owned());
    let words = tool_line::split(&line)
        .map_err(|why| Failure::usage(format!("--transport is not a command: {why}")))?;
    if words.first().is_none_or(String::is_empty) {
        return Err(Failure::usage(
            "--transport is a command and got none; leave it out to use ssh",
        ));
    }
    Ok(words)
}

fn peer(parsed: &Parsed) -> Result<NodesCommand, Failure> {
    parsed.allow(&["transport", "program"], "sync peer")?;
    let [remote] = parsed.exactly::<1>("sync peer")?;
    // ssh would take it for an option of its own, and there are options that run commands.
    if remote.is_empty() || remote.starts_with('-') || remote.chars().any(char::is_control) {
        return Err(Failure::usage(
            "the remote is the name of a machine, as ssh takes it: `kioku sync peer node-b`; it does not start with a dash",
        ));
    }
    let program = parsed.one("program")?.unwrap_or_else(|| PROGRAM.to_owned());
    if program.trim().is_empty() || program.chars().any(char::is_control) {
        return Err(Failure::usage(
            "--program is how kioku is called in the other machine, in one line; leave it out to call it `kioku`",
        ));
    }
    Ok(NodesCommand::Peer {
        remote: remote.clone(),
        transport: transport(parsed.one("transport")?)?,
        program,
    })
}

/// Reads `kioku sync` and its command.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    let none = |options: &[&str], command: &str| {
        parsed.allow(options, command)?;
        parsed.exactly::<0>(command).map(|_| ())
    };
    let read = match parsed.words.get(1).map(String::as_str) {
        Some("status") => {
            none(&[], "sync status")?;
            NodesCommand::Status
        }
        Some("export") => {
            none(&["since", "out"], "sync export")?;
            NodesCommand::Export {
                since: parsed.one("since")?,
                out: parsed.one("out")?,
            }
        }
        Some("import") => {
            none(&["in"], "sync import")?;
            NodesCommand::Import {
                path: parsed.one("in")?,
            }
        }
        Some("peer") => peer(parsed)?,
        Some("settle") => {
            parsed.allow(&[], "sync settle")?;
            let [dispute] = parsed.exactly::<1>("sync settle")?;
            NodesCommand::Settle {
                dispute: dispute.clone(),
            }
        }
        Some("new-node") => {
            none(&[], "sync new-node")?;
            NodesCommand::NewNode
        }
        _ => return Err(Failure::usage(crate::help::usage("sync"))),
    };
    Ok(Command::Nodes(read))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(given: Option<&str>) -> Vec<String> {
        transport(given.map(str::to_owned)).unwrap_or_default()
    }

    // the ssh of nobody's choice does not wait for ever, and the one that the person gives is called as it was given.
    #[test]
    fn only_the_default_transport_has_limits_of_time() {
        assert_eq!(
            words(None),
            [
                "ssh",
                "-o",
                "ConnectTimeout=15",
                "-o",
                "ServerAliveInterval=15"
            ]
        );
        assert_eq!(words(Some("ssh -p 2222")), ["ssh", "-p", "2222"]);
    }
}
