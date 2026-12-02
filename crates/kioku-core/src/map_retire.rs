//! Retiring the cables that a memory said, by the two things they join and their kind: all the live cables of that memory with
//! that union, whatever their state and whoever said them. A cable of another memory, of a paper, of another kind or the other
//! way round stays.

use crate::error::{Error, Result};
use crate::map_cable_text::RetireSpec;
use crate::map_resolve::{Resolved, Resolver};

/// A cable that a declaration retired.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetiredCable {
    /// The thing it left from, as the answers write it.
    pub from: String,
    /// Its kind.
    pub kind: &'static str,
    /// The thing it went to, as the answers write it.
    pub to: String,
    /// Its state.
    pub state: String,
    /// The day of its memory.
    pub said_on: String,
    /// Who declared it.
    pub agent: String,
}

/// What retiring did: the cables, and the things on their sides, each once.
pub(crate) struct Retired {
    pub(crate) cables: Vec<RetiredCable>,
    pub(crate) sides: Vec<i64>,
}

/// A union as it was written once its sides are things: from, kind, to.
type Union = (Resolved, &'static str, Resolved);

impl Resolver<'_> {
    /// The live cables of the memory that join the two things with the kind: number, state, day and agent.
    fn live_between(
        &self,
        memory: i64,
        (from, kind, to): (i64, &str, i64),
    ) -> Result<Vec<(i64, String, String, String)>> {
        let mut statement = self.conn.prepare(
            "SELECT id, state, said_on, agent FROM cable WHERE memory = ?1 AND from_thing = ?2 AND kind = ?3 \
             AND to_thing = ?4 AND retired_at IS NULL ORDER BY id",
        )?;
        let rows = statement
            .query_map((memory, from, kind, to), |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Retires the cables of each union that the order names, in the name of the caller. The sides are looked for as the sides
    /// of a cable are, so nothing is made or given a kind; two unions that are the same things with the same kind are one; and
    /// a union with no live cable of the memory refuses the whole order.
    pub(crate) fn retire(&self, memory: i64, specs: &[RetireSpec]) -> Result<Retired> {
        let mut unions: Vec<Union> = Vec::new();
        for spec in specs {
            let from = self.side(&spec.from)?;
            let to = self.side(&spec.to)?;
            let known = unions
                .iter()
                .any(|(a, kind, b)| a.id == from.id && *kind == spec.kind && b.id == to.id);
            if !known {
                unions.push((from, spec.kind, to));
            }
        }
        let mut retired = Retired {
            cables: Vec::new(),
            sides: Vec::new(),
        };
        for (from, kind, to) in &unions {
            let live = self.live_between(memory, (from.id, *kind, to.id))?;
            if live.is_empty() {
                return Err(Error::Refused(format!(
                    "memory #{memory} has no live cable {} | {kind} | {} to retire: a cable of another memory, of a paper or the other way round is not retired from here",
                    self.label(&from.name, &from.drawer),
                    self.label(&to.name, &to.drawer)
                )));
            }
            for (id, state, said_on, agent) in live {
                self.conn.execute(
                    "UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = ?1 \
                     WHERE id = ?2 AND retired_at IS NULL",
                    (&self.agent.name, id),
                )?;
                retired.cables.push(RetiredCable {
                    from: self.label(&from.name, &from.drawer),
                    kind,
                    to: self.label(&to.name, &to.drawer),
                    state,
                    said_on,
                    agent,
                });
            }
            for id in [from.id, to.id] {
                if !retired.sides.contains(&id) {
                    retired.sides.push(id);
                }
            }
        }
        Ok(retired)
    }
}
