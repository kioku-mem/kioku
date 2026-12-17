//! Showing what a declaration did, and the line that says that the things of a saved memory were not noted.

use crate::map_declare::{Wired, WiredThing};
use crate::render::{escape_line, kind_said};
use std::fmt::Write as _;

fn thing_line(thing: &WiredThing, memory_drawer: &str) -> String {
    let mut line = format!(
        "  thing {} | {} | {}",
        escape_line(&thing.name),
        thing.how.as_str(),
        kind_said(thing.kind.as_deref())
    );
    if thing.drawer != memory_drawer {
        line.push_str(" | drawer ");
        line.push_str(&thing.drawer);
    }
    if let Some(alias) = &thing.via {
        line.push_str(" | alias ");
        line.push_str(&escape_line(alias));
    }
    line
}

/// The answer of `wire`: one line with the counts, then a line for each thing, alias, retired cable and cable, the other
/// states of each cable, and the mentions that were retired.
#[must_use]
pub fn wired_report(wired: &Wired) -> String {
    let new_aliases = wired.aliases.iter().filter(|given| !given.already).count();
    let new_cables = wired.cables.iter().filter(|cable| !cable.already).count();
    let mut text = format!(
        "wired #{} | things {} | cables {new_cables} | retired {} | aliases {new_aliases}\n",
        wired.memory,
        wired.things.len(),
        wired.retired.len()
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
    for cable in &wired.retired {
        let origin = cable
            .denied_in
            .map_or_else(String::new, |memory| format!(" | from #{memory}"));
        writeln!(
            text,
            "  retired {} | {} | {} | {} | {} | declared by {}{origin}",
            cable.from,
            cable.kind,
            cable.to,
            escape_line(&cable.state),
            cable.said_on,
            escape_line(&cable.agent)
        )
        .ok();
    }
    for cable in &wired.cables {
        let tail = if cable.already {
            " | already there"
        } else {
            ""
        };
        writeln!(
            text,
            "  cable {} | {} | {} | {} | {}{tail}",
            cable.from, cable.kind, cable.to, cable.state, cable.said_on
        )
        .ok();
        for other in &cable.others {
            writeln!(
                text,
                "    other state {} | {} | {} | declared by {}",
                escape_line(&other.state),
                other.said_on,
                escape_line(&other.origin),
                escape_line(&other.agent)
            )
            .ok();
        }
    }
    for thing in &wired.mentions_retired {
        writeln!(text, "  mention retired {thing}").ok();
    }
    text
}

/// The line that follows the answer of `save` when the things of the memory could not be noted: the memory is saved, why the
/// things were not noted and how to say them.
#[must_use]
pub fn not_noted_line(memory: i64, why: &str) -> String {
    let why = why.replace(['\n', '\r'], " ");
    format!(
        "note: memory #{memory} is saved, but its things were not noted ({why}); wire them with: kioku wire {memory} --thing \"<name>:<kind>\"\n"
    )
}
