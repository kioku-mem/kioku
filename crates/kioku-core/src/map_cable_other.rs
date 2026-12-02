//! The cables that a union has alive in other states: what the answer shows under the line of a cable.

use crate::error::Result;
use crate::map_lists::STATES;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, map_reach};
use crate::map_resolve::{Resolved, Resolver};
use crate::render::escape_line;

/// A cable that the same union has, in another state, as the answer says it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OtherState {
    /// Its state.
    pub state: String,
    /// The day of its memory, or of its paper.
    pub said_on: String,
    /// Where it comes from: `#<number>` for a memory, `paper <name>` for a paper.
    pub origin: String,
    /// Who declared it.
    pub agent: String,
}

impl Resolver<'_> {
    /// The cables of the union, alive, in each state other than `state`: the newest of each state that the caller may know, from a
    /// memory that is current or from a paper.
    pub(crate) fn other_states(
        &self,
        (from, to): (&Resolved, &Resolved),
        kind: &str,
        state: &str,
    ) -> Result<Vec<OtherState>> {
        let mut statement = self.conn.prepare(
            "SELECT c.state, c.said_on, c.memory, c.paper, c.agent, m.drawer, d.class FROM cable AS c \
             LEFT JOIN memory AS m ON m.id = c.memory LEFT JOIN drawer AS d ON d.id = m.drawer \
             WHERE c.from_thing = ?1 AND c.kind = ?2 AND c.to_thing = ?3 AND c.state <> ?4 AND c.retired_at IS NULL \
             AND (c.memory IS NULL OR m.state = 'current') ORDER BY c.said_on DESC, c.id DESC",
        )?;
        let rows = statement
            .query_map((from.id, kind, to.id, state), |row| {
                Ok((
                    (row.get::<_, String>(0)?, row.get::<_, String>(1)?),
                    (
                        row.get::<_, Option<i64>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ),
                    row.get::<_, String>(4)?,
                    (
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<String>>(6)?,
                    ),
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut newest: Vec<OtherState> = Vec::new();
        for ((other, said_on), (memory, paper), agent, (drawer, class)) in rows {
            let place = match (
                drawer.as_deref(),
                class.as_deref().and_then(DrawerClass::from_stored),
            ) {
                (Some(drawer), Some(class)) => Some(DrawerPlace { drawer, class }),
                _ => None,
            };
            let row = MapRow::Cable {
                from: DrawerPlace {
                    drawer: &from.drawer,
                    class: from.class,
                },
                to: DrawerPlace {
                    drawer: &to.drawer,
                    class: to.class,
                },
                memory: place,
            };
            if !map_reach(&self.viewer, &row) || newest.iter().any(|one| one.state == other) {
                continue;
            }
            let origin = match (memory, paper) {
                (Some(number), _) => format!("#{number}"),
                (None, Some(paper)) => format!("paper {}", escape_line(&paper)),
                (None, None) => continue,
            };
            newest.push(OtherState {
                state: other,
                said_on,
                origin,
                agent,
            });
        }
        let position = |state: &str| STATES.iter().position(|entry| entry.value == state);
        newest.sort_by_key(|one| position(&one.state));
        Ok(newest)
    }
}
