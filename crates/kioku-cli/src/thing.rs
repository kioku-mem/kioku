//! The `kioku thing` command: show a thing with its aliases, its cables and the memories that talk about it.

use crate::args::Command;
use crate::failure::Failure;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render_thing::thing_report;
use kioku_core::search::Scope;
use kioku_core::{Store, ThingAsk, context, read_name};
use std::io::Write;

const USAGE: &str = "thing <name>[:<kind>] [--drawer <id> | --all] [--all-cables]";

pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "all", "all-cables"], "thing")?;
    let [text] = parsed.exactly(1, USAGE)? else {
        return Err(Failure::usage(format!("usage: kioku {USAGE}")));
    };
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to look in one drawer or --all to look in every drawer, not both",
        ));
    }
    Ok(Command::Thing {
        name: read_name(text)?,
        drawer,
        all,
        all_cables: parsed.flag("all-cables"),
    })
}

pub(crate) fn run(command: &Command, out: &mut dyn Write) -> Result<(), Failure> {
    let Command::Thing {
        name,
        drawer,
        all,
        all_cables,
    } = command
    else {
        return Ok(());
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let store = Store::open(&home)?;
    let folder = if *all || drawer.is_some() {
        None
    } else {
        context::folder(&home, &current_dir()?)
    };
    let scope = match (*all, drawer) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder.as_deref()),
    };
    let ask = ThingAsk {
        name,
        scope,
        all_cables: *all_cables,
    };
    let view = store.thing(&caller, &ask)?;
    say(out, &thing_report(&view))
}
