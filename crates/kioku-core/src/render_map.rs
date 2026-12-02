//! Showing what a declaration did, and the line that says that the things of a saved memory were not noted.

use crate::map_declare::{Wired, WiredThing};
use crate::render::escape_line;
use std::fmt::Write as _;

fn thing_line(thing: &WiredThing, memory_drawer: &str) -> String {
    let mut line = format!(
        "  thing {} | {} | {}",
        escape_line(&thing.name),
        thing.how.as_str(),
        thing.kind.as_deref().unwrap_or("no kind")
    );
    if thing.drawer != memory_drawer {
        line.push_str(" | ");
        line.push_str(&thing.drawer);
    }
    if let Some(alias) = &thing.via {
        line.push_str(" | alias ");
        line.push_str(&escape_line(alias));
    }
    line
}

/// The answer of `wire`: one line with the counts, a line for each thing and a line for each alias.
#[must_use]
pub fn wired_report(wired: &Wired) -> String {
    let new_aliases = wired.aliases.iter().filter(|given| !given.already).count();
    let mut text = format!(
        "wired #{} | things {} | cables 0 | retired 0 | aliases {new_aliases}\n",
        wired.memory,
        wired.things.len()
    );
    for thing in &wired.things {
        text.push_str(&thing_line(thing, &wired.drawer));
        text.push('\n');
    }
    for given in &wired.aliases {
        let tail = if given.already {
            " | already there"
        } else {
            ""
        };
        writeln!(
            text,
            "  alias {} | {}{tail}",
            escape_line(&given.alias),
            escape_line(&given.thing)
        )
        .ok();
    }
    text
}

/// The line that follows the answer of `save` when the things of the memory could not be noted: the memory is saved, why the
/// things were not noted and how to say them.
#[must_use]
pub fn not_noted_line(memory: i64, why: &str) -> String {
    let why = why.replace(['\n', '\r'], " ");
    format!(
        "note: memory #{memory} is saved, but its things were not noted ({why}); note them with: kioku wire {memory} --thing \"<name>:<kind>\"\n"
    )
}
