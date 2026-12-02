//! The `kioku admin thing` commands of the owner: merge a thing into another one and move a thing to another drawer.

use crate::admin::say;
use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use kioku_core::render_join::{merged_report, moved_report};
use kioku_core::{MoveAsk, Store};
use std::io::Write;

/// What the owner asked for about things.
#[derive(Debug, Eq, PartialEq)]
pub enum ThingOrder {
    /// Merge a thing into another one.
    Merge { from: String, into: String },
    /// Move a thing to another drawer.
    Move {
        name: String,
        from: String,
        to: String,
    },
}

const MERGE: &str = "admin thing merge <name> --into <name>";
const MOVE: &str = "admin thing move <name> --from <drawer> --to <drawer>";

/// Reads `kioku admin thing merge|move`. The line is read before the house is opened and before it is asked who calls.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    match parsed.words.get(2).map(String::as_str) {
        Some("merge") => merge(parsed),
        Some("move") => mv(parsed),
        _ => Err(Failure::usage(format!(
            "usage: kioku {MERGE} | move <name> --from <drawer> --to <drawer>"
        ))),
    }
}

fn merge(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["into"], "admin thing merge")?;
    let into = parsed.required("into")?;
    let [from] = parsed.exactly(1, MERGE)? else {
        return Err(Failure::usage(format!("usage: kioku {MERGE}")));
    };
    Ok(Command::ThingOrders(ThingOrder::Merge {
        from: from.clone(),
        into,
    }))
}

fn mv(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["from", "to"], "admin thing move")?;
    let from = parsed.required("from")?;
    let to = parsed.required("to")?;
    let [name] = parsed.exactly(1, MOVE)? else {
        return Err(Failure::usage(format!("usage: kioku {MOVE}")));
    };
    Ok(Command::ThingOrders(ThingOrder::Move {
        name: name.clone(),
        from,
        to,
    }))
}

/// Runs a merge or a move for the owner, who was already asked for.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(
    order: &ThingOrder,
    caller: Option<&str>,
    store: &mut Store,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let text = match order {
        ThingOrder::Merge { from, into } => merged_report(&store.merge_things(caller, from, into)?),
        ThingOrder::Move { name, from, to } => {
            moved_report(&store.move_thing(caller, &MoveAsk { name, from, to })?)
        }
    };
    say(out, &text)
}
