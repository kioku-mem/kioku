//! The `kioku wire` command: say what a memory talks about.

use crate::args::Command;
use crate::failure::Failure;
use crate::hash_hint::exactly_numbered;
use crate::memory_args;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{locate_home, required_agent};
use kioku_core::render_map::wired_report;
use kioku_core::{AliasSpec, Store, ThingRef, WireRequest, read_alias, read_ref};
use std::io::Write;

/// The things that the `--thing` options of a command name, read before anything is written.
pub(crate) fn things(parsed: &Parsed) -> Result<Vec<ThingRef>, Failure> {
    parsed
        .values("thing")
        .iter()
        .map(|text| read_ref(text).map_err(Failure::from))
        .collect()
}

fn aliases(parsed: &Parsed) -> Result<Vec<AliasSpec>, Failure> {
    parsed
        .values("alias")
        .iter()
        .map(|text| read_alias(text).map_err(Failure::from))
        .collect()
}

pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["thing", "alias", "here"], "wire")?;
    let [text] = exactly_numbered(
        parsed,
        1,
        "wire <number>",
        (1, "kioku wire 5 --thing <name>:<kind>"),
    )?
    else {
        return Err(Failure::usage(
            "usage: kioku wire <number> [--thing <name>[:<kind>]]... [--alias \"<other name> = <thing>\"]... [--here]",
        ));
    };
    let number = memory_args::number(text)?;
    let things = things(parsed)?;
    let aliases = aliases(parsed)?;
    if things.is_empty() && aliases.is_empty() {
        return Err(Failure::usage(
            "nothing to say: give --thing <name>[:<kind>] or --alias \"<other name> = <thing>\"",
        ));
    }
    Ok(Command::Wire {
        number,
        things,
        aliases,
        here: parsed.flag("here"),
    })
}

pub(crate) fn run(command: &Command, out: &mut dyn Write) -> Result<(), Failure> {
    let Command::Wire {
        number,
        things,
        aliases,
        here,
    } = command
    else {
        return Ok(());
    };
    let request = WireRequest {
        memory: *number,
        things,
        aliases,
        here: *here,
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let mut store = Store::open(&home)?;
    let wired = store.wire(&caller, &request)?;
    say(out, &wired_report(&wired))
}
