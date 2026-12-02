//! The cables of a thing as `kioku thing` shows them: the ones that the viewer sees, with the memory that retired a cable looked at
//! like any other memory, joined into one line for each union, state, live or retired, and memory that denied it, in a fixed order,
//! and cut after twenty live lines unless all of them are asked for. Every number is counted after what is not seen is gone.

use crate::error::Result;
use crate::map_cables_rows::{Key, Row, seen_cables};
use crate::map_find::FoundThing;
use crate::map_reach::MapViewer;
use rusqlite::Connection;
use std::cmp::Ordering;

/// How many live lines are shown unless all of them are asked for.
pub const CABLES_SHOWN: usize = 20;

/// One line of the cables of a thing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CableLine {
    /// Whether the thing is the side that the cable leaves from.
    pub out: bool,
    /// The kind of the cable.
    pub kind: String,
    /// The name of the thing on the other side.
    pub other: String,
    /// The kind of that thing, when it has one.
    pub other_kind: Option<String>,
    /// The state of the cable.
    pub state: String,
    /// The day of the newest cable of the line.
    pub day: String,
    /// Where the newest cable comes from: `#<number>` with a mark when the memory is not current, or `paper <path>`.
    pub origin: String,
    /// How many more cables the line joins.
    pub more: usize,
    /// For a retired line: the day, who retired it and the memory that denied it when the viewer sees it.
    pub retired: Option<Retirement>,
}

/// How a line was retired.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Retirement {
    /// The day.
    pub day: String,
    /// Who retired it.
    pub by: String,
    /// The memory that denied it, when there is one and the viewer sees it.
    pub from: Option<i64>,
}

/// The cables of a thing: the lines to show and the counts of what the viewer sees.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Cables {
    /// The lines in order: live lines, cut after `CABLES_SHOWN`, and with all of them the retired lines too.
    pub lines: Vec<CableLine>,
    /// How many live lines there are in all.
    pub live_lines: usize,
    /// How many retired cables there are.
    pub retired: usize,
    /// Whether the retired lines are in `lines`.
    pub all: bool,
}

/// Where a kind of thing goes in the order: the flow, the papers, the channels, the people and the agents first, the programs and the
/// data last, and everything else, with the things that have no kind, between.
fn rank(kind: Option<&str>) -> u8 {
    match kind {
        Some("flow" | "paper" | "channel" | "person" | "agent") => 0,
        Some("program" | "data") => 2,
        _ => 1,
    }
}

struct Group {
    line: CableLine,
    sort: (u8, String, i64, String, i64, String, String, bool, i64),
}

fn newest(rows: &[&Row]) -> Option<usize> {
    rows.iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| (&a.day, a.id).cmp(&(&b.day, b.id)))
        .map(|(at, _)| at)
}

fn grouped(rows: &[Row], thing: i64, all: bool) -> Vec<Group> {
    let mut keys: Vec<&Key> = Vec::new();
    for row in rows {
        if !keys.contains(&&row.key) {
            keys.push(&row.key);
        }
    }
    let day_of_union = |out: bool, other: i64, kind: &str| {
        rows.iter()
            .filter(|row| {
                let (o, i, k, _, retired, _) = &row.key;
                *o == out && *i == other && k == kind && (all || !retired)
            })
            .map(|row| row.day.clone())
            .max()
            .unwrap_or_default()
    };
    let mut groups = Vec::new();
    for key in keys {
        let members: Vec<&Row> = rows.iter().filter(|row| &row.key == key).collect();
        let Some(at) = newest(&members) else { continue };
        let Some(top) = members.get(at) else { continue };
        let (out, other, kind, state, retired, denied) = key;
        if *retired && !all {
            continue;
        }
        let (from_id, to_id) = if *out {
            (thing, *other)
        } else {
            (*other, thing)
        };
        let line = CableLine {
            out: *out,
            kind: kind.clone(),
            other: top.other.0.clone(),
            other_kind: top.other.1.clone(),
            state: state.clone(),
            day: top.day.clone(),
            origin: top.origin.clone(),
            more: members.len().saturating_sub(1),
            retired: top.retired.clone(),
        };
        let sort = (
            rank(top.other.1.as_deref()),
            day_of_union(*out, *other, kind),
            from_id,
            kind.clone(),
            to_id,
            top.day.clone(),
            state.clone(),
            *retired,
            denied.unwrap_or(0),
        );
        groups.push(Group { line, sort });
    }
    groups
}

fn order(a: &Group, b: &Group) -> Ordering {
    let (x, y) = (&a.sort, &b.sort);
    x.0.cmp(&y.0)
        .then_with(|| y.1.cmp(&x.1))
        .then_with(|| x.2.cmp(&y.2))
        .then_with(|| x.3.cmp(&y.3))
        .then_with(|| x.4.cmp(&y.4))
        .then_with(|| y.5.cmp(&x.5))
        .then_with(|| x.6.cmp(&y.6))
        .then_with(|| x.7.cmp(&y.7))
        .then_with(|| x.8.cmp(&y.8))
}

/// The cables of a thing that the viewer sees. Without `all` the retired ones are only counted and the live lines stop at
/// `CABLES_SHOWN`.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn cables_of(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    found: &FoundThing,
    all: bool,
) -> Result<Cables> {
    let rows = seen_cables(conn, viewer, found)?;
    let retired = rows.iter().filter(|row| row.retired.is_some()).count();
    let mut groups = grouped(&rows, found.id, all);
    groups.sort_by(order);
    let live_lines = groups.iter().filter(|g| g.line.retired.is_none()).count();
    let mut lines: Vec<CableLine> = groups.into_iter().map(|group| group.line).collect();
    if !all {
        lines.truncate(CABLES_SHOWN);
    }
    Ok(Cables {
        lines,
        live_lines,
        retired,
        all,
    })
}
