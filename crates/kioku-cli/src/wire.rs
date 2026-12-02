//! The `kioku wire` command: say what a memory talks about, the cables that join the things it names, and the cables it no longer
//! holds.

use crate::args::Command;
use crate::failure::Failure;
use crate::hash_hint::{exactly_numbered, with_hint};
use crate::memory_args;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{locate_home, required_agent};
use crate::wire_help;
use kioku_core::render_map::wired_report;
use kioku_core::{
    AliasSpec, CableSpec, RetireSpec, Store, ThingRef, WireRequest, read_alias, read_cable,
    read_ref, read_retire,
};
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

fn cables(parsed: &Parsed) -> Result<Vec<CableSpec>, Failure> {
    parsed
        .values("cable")
        .iter()
        .map(|text| read_cable(text).map_err(Failure::from))
        .collect()
}

fn retires(parsed: &Parsed) -> Result<Vec<RetireSpec>, Failure> {
    parsed
        .values("retire")
        .iter()
        .map(|text| read_retire(text).map_err(Failure::from))
        .collect()
}

pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &["thing", "alias", "cable", "retire", "here", "new"],
        "wire",
    )?;
    if parsed.words.len() <= 1 {
        return Err(with_hint(
            &Failure::usage(wire_help::text()),
            "kioku wire 5 --thing <name>:<kind>",
        ));
    }
    let [text] = exactly_numbered(
        parsed,
        1,
        "wire <number>",
        (1, "kioku wire 5 --thing <name>:<kind>"),
    )?
    else {
        return Err(Failure::usage(
            "usage: kioku wire <number> [--thing <name>[:<kind>]]... [--cable \"<cable>\"]... [--retire \"<union>\"]... [--alias \"<other name> = <thing>\"]... [--here] [--new]",
        ));
    };
    let number = memory_args::number(text)?;
    let things = things(parsed)?;
    let aliases = aliases(parsed)?;
    let cables = cables(parsed)?;
    let retires = retires(parsed)?;
    if things.is_empty() && aliases.is_empty() && cables.is_empty() && retires.is_empty() {
        return Err(Failure::usage(
            "nothing to say: give --thing <name>[:<kind>], --cable, --retire or --alias \"<other name> = <thing>\"; `kioku wire` alone shows how to write them",
        ));
    }
    Ok(Command::Wire {
        number,
        things,
        aliases,
        cables,
        retires,
        here: parsed.flag("here"),
        new: parsed.flag("new"),
    })
}

pub(crate) fn run(command: &Command, out: &mut dyn Write) -> Result<(), Failure> {
    let Command::Wire {
        number,
        things,
        aliases,
        cables,
        retires,
        here,
        new,
    } = command
    else {
        return Ok(());
    };
    let request = WireRequest {
        memory: *number,
        things,
        aliases,
        cables,
        retires,
        here: *here,
        new: *new,
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let mut store = Store::open(&home)?;
    let wired = store.wire(&caller, &request)?;
    say(out, &wired_report(&wired))
}
