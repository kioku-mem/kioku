//! Running `kioku sync`: crossing the memory with the other machines of its owner.

use crate::failure::Failure;
use crate::nodes_args::NodesCommand;
use crate::nodes_transport::Way;
use crate::notes::say;
use crate::{nodes_file, nodes_peer, session};
use kioku_core::Store;
use kioku_core::render::escape_line;
use kioku_core::render_sync::{sync_import_report, sync_settled_line, sync_status_report};
use std::io::{Read, Write};

fn export(
    store: &mut Store,
    caller: &str,
    (since, path): (Option<&str>, Option<&str>),
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let package = store.sync_export(caller, since)?;
    let Some(path) = path else {
        return say(out, &package.text);
    };
    nodes_file::store(path, &package.text)?;
    let whole = if package.whole_instead {
        " | that cursor is not of this node, so it has everything"
    } else {
        ""
    };
    say(
        out,
        &format!(
            "exported {} rows after {} to {} | cursor {}{whole}\n",
            package.rows,
            package.since,
            escape_line(path),
            package.cursor
        ),
    )
}

/// Runs one command of `kioku sync`.
pub(crate) fn run(
    command: &NodesCommand,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let caller = session::required_agent()?;
    let (_, mut store) = session::open_store()?;
    match command {
        NodesCommand::Status => say(out, &sync_status_report(&store.sync_status(&caller)?)),
        NodesCommand::Export { since, out: path } => export(
            &mut store,
            &caller,
            (since.as_deref(), path.as_deref()),
            out,
        ),
        NodesCommand::Import { path } => {
            let text = match path {
                Some(path) => nodes_file::load(path)?,
                None => nodes_file::read(input, "the standard input")?,
            };
            say(
                out,
                &sync_import_report(&store.sync_import(&caller, &text)?),
            )
        }
        NodesCommand::Peer {
            remote,
            transport,
            program,
        } => nodes_peer::run(
            &mut store,
            &caller,
            &Way {
                transport,
                remote,
                program,
            },
            out,
        ),
        NodesCommand::Settle { dispute } => say(
            out,
            &sync_settled_line(&store.sync_settle(&caller, dispute)?),
        ),
        NodesCommand::NewNode => {
            let node = store.sync_new_node(&caller)?;
            say(
                out,
                &format!(
                    "this house is now the node {node}; its next crossing with each other one is whole\n"
                ),
            )
        }
    }
}
