//! Showing what the map adds to a search: a block for each thing the words name, with its live cables as names, and the
//! block of the memories the map connects.

use crate::render::escape_line;
use crate::render_search::hit_header;
use crate::search::{Neighbour, ThingBlock};
use std::fmt::Write;

/// The block of a thing: its first line as `kioku thing` writes it, a line for each kind and way of its live cables with
/// the names of the other side, and the line with the order that shows all of it.
fn write_thing(out: &mut String, block: &ThingBlock) {
    let thing = &block.thing;
    let name = escape_line(&thing.name);
    write!(
        out,
        "thing {name} | {} | drawer {}",
        thing.kind.as_deref().unwrap_or("no kind"),
        thing.drawer
    )
    .ok();
    if block.fixed {
        out.push_str(" | fixed");
    }
    out.push('\n');
    if block.cables.is_empty() {
        out.push_str("  cables: none\n");
    }
    for group in &block.cables {
        let mut names: Vec<String> = group.names.iter().map(|other| escape_line(other)).collect();
        if group.more > 0 {
            names.push(format!("and {} more", group.more));
        }
        if group.out {
            writeln!(out, "  {name} {}: {}", group.kind, names.join(", ")).ok();
        } else {
            writeln!(out, "  {} {name}: {}", group.kind, names.join(", ")).ok();
        }
    }
    match &block.order {
        Some(order) => writeln!(out, "  all of it: {order}"),
        None => writeln!(
            out,
            "  all of it: kioku thing <name>:<kind> --drawer {} --all-cables",
            thing.drawer
        ),
    }
    .ok();
}

/// The blocks of the things the words name, in order.
pub(crate) fn write_things(out: &mut String, things: &[ThingBlock]) {
    for block in things {
        write_thing(out, block);
    }
}

/// The block of the memories the map connects: a head, then each memory as its first line with the thing that links it.
/// Nothing is written when there is none.
pub(crate) fn write_neighbours(out: &mut String, neighbours: &[Neighbour], viewer: &str) {
    if neighbours.is_empty() {
        return;
    }
    out.push_str("connected by the map:\n");
    for neighbour in neighbours {
        let hit = &neighbour.hit;
        let via = &neighbour.via;
        let thing = escape_line(&via.thing);
        let how = match &via.cable {
            Some((true, kind, named)) => format!(" ({thing} {kind} {})", escape_line(named)),
            Some((false, kind, named)) => format!(" ({} {kind} {thing})", escape_line(named)),
            None => String::new(),
        };
        writeln!(
            out,
            "{} | names {thing}{how}",
            hit_header(hit, viewer, &escape_line(&hit.title))
        )
        .ok();
    }
}
