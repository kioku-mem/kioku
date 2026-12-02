//! The stop of `wire`: a thing with a kind that the order would make is not made when the drawer of the memory, or `home` when the
//! caller sees it, already has one that looks like it. The order is resolved first, with the turn to write already taken, and then
//! decided: the things are made inside the transaction, and an order that stops or fails is rolled back, so nothing of it stays.

use crate::error::{Error, Result};
use crate::map_alike::{Alike, Floor, Look, Until, alike_things, listed};
use crate::map_resolve::{How, Resolved, Resolver};
use crate::render::escape_line;
use rusqlite::Connection;

/// A thing that the order makes and the things that look like it.
pub(crate) struct Block {
    /// Its name as it was written.
    name: String,
    /// Its kind.
    kind: String,
    /// The drawer it is made in.
    drawer: String,
    /// The things that look like it.
    alike: Vec<Alike>,
}

/// The place of the first time that a thing was written in the order, whatever it was called then.
fn first_written(settled: &[(usize, Resolved)], id: i64) -> usize {
    settled
        .iter()
        .filter(|(_, found)| found.id == id)
        .map(|(index, _)| *index)
        .min()
        .unwrap_or(usize::MAX)
}

/// The last thing and the last alias that exist before the order writes anything: what the order writes itself has a higher number
/// and does not count as alike to what the same order makes.
pub(crate) fn before(conn: &Connection) -> Result<Until> {
    let thing: i64 =
        conn.query_row("SELECT ifnull(max(id), 0) FROM thing", [], |row| row.get(0))?;
    let alias: i64 = conn.query_row("SELECT ifnull(max(id), 0) FROM thing_alias", [], |row| {
        row.get(0)
    })?;
    Ok(Until { thing, alias })
}

impl Resolver<'_> {
    /// For each thing with a kind that the order made, in the order it was first written, the things that were there before the order
    /// that look like it. With `--here`, and from a memory that is not in `home`, the thing of `home` that is called the same is left
    /// out: the order asked to make it here.
    pub(crate) fn alike_to_new(
        &self,
        here: bool,
        until: Until,
        settled: &[(usize, Resolved)],
    ) -> Result<Vec<Block>> {
        let mut made: Vec<&(usize, Resolved)> = settled
            .iter()
            .filter(|(_, found)| found.how == How::New && found.kind.is_some())
            .collect();
        made.sort_by_key(|(_, found)| first_written(settled, found.id));
        let adopted: Vec<i64> = settled
            .iter()
            .filter(|(_, found)| found.how == How::Adopted)
            .map(|(_, found)| found.id)
            .collect();
        let drawers = self.here_and_home();
        let mut blocks: Vec<Block> = Vec::new();
        let mut done: Vec<i64> = Vec::new();
        for (_, found) in made {
            let (Some(kind), false) = (&found.kind, done.contains(&found.id)) else {
                continue;
            };
            done.push(found.id);
            let leave_out = (here && self.drawer != self.home)
                .then_some((self.home.as_str(), found.plain.as_str()));
            let look = Look {
                drawers: &drawers,
                plain: &found.plain,
                floor: Floor::Stops,
                until,
                leave_out,
            };
            let mut alike = alike_things(self.conn, &self.viewer, &look)?;
            for one in &mut alike {
                if adopted.contains(&one.thing.id) {
                    one.thing.kind = None;
                }
            }
            if !alike.is_empty() {
                blocks.push(Block {
                    name: found.name.clone(),
                    kind: kind.clone(),
                    drawer: found.drawer.clone(),
                    alike,
                });
            }
        }
        Ok(blocks)
    }
}

const EXITS: [&str; 3] = [
    "if it is one of those, name it with its kind: --thing \"<name>:<kind>\"",
    "if the memory calls one of those by another name, give it as an alias: --alias \"<the name the memory uses> = <name>:<kind>\"",
    "if it is another thing, repeat the same command with --new",
];

/// The blocks and the three exits, one thing after the other, with no line break at the end.
fn body(blocks: &[Block]) -> String {
    let mut lines: Vec<String> = Vec::new();
    for block in blocks {
        lines.push(format!(
            "  new {} | {} | drawer {}",
            escape_line(&block.name),
            block.kind,
            block.drawer
        ));
        lines.extend(listed(&block.alike, ("    ", "like ")));
    }
    lines.extend(EXITS.iter().map(|line| (*line).to_owned()));
    lines.join("\n")
}

/// Decides what the order does, once it is resolved: `Ok` when it is written, and an error when it is not. In this order: `--new`
/// with nothing alike is badly used (code 2); else a failure is refused (code 1), with the alike things after it unless `--new`
/// was given; else alike things without `--new` stop the order with a question (code 4).
///
/// # Errors
/// Returns the refusal, the bad use or the question, and the order writes nothing.
pub(crate) fn decide(
    memory: i64,
    new: bool,
    failure: Option<Error>,
    blocks: &[Block],
) -> Result<()> {
    let stops = !blocks.is_empty();
    if new && !stops {
        return Err(Error::Usage(
            "--new only works after the command stopped for similar things, and this one would not stop: leave out --new".to_owned(),
        ));
    }
    match (failure, stops && !new) {
        (Some(Error::Refused(text)), true) => Err(Error::Refused(format!(
            "{text}\nalso, these new things look like others that exist:\n{}",
            body(blocks)
        ))),
        (Some(failure), _) => Err(failure),
        (None, true) => Err(Error::Asked(format!(
            "stopped before wiring #{memory} | these new things look like others that exist\n{}",
            body(blocks)
        ))),
        (None, false) => Ok(()),
    }
}
