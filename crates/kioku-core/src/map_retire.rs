//! Retiring cables by the two things they join and their kind. Without a phrase it retires the live cables of the memory of the
//! order, whatever their state. With the phrase of the memory that denies them it retires the live cables of that union that any
//! memory said and that the caller may write, in the same world as the memory of the order, and notes which memory denies them and
//! with what phrase. A cable of a paper is retired by no order.

use crate::error::{Error, Result};
use crate::map_cable::{MemoryText, found_phrases};
use crate::map_cable_text::{Phrases, RetireSpec};
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, map_reach};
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
    /// The memory the cable came from, when it was retired with a phrase.
    pub denied_in: Option<i64>,
}

/// What retiring did: the cables, and the memory and the thing of each side of each cable, so that the mention that a cable held is
/// looked at once the order is done.
pub(crate) struct Retired {
    pub(crate) cables: Vec<RetiredCable>,
    pub(crate) sides: Vec<(i64, i64)>,
}

/// A union as it was written once its sides are things, with the phrases when one of its `--retire` has them.
struct Union {
    from: Resolved,
    kind: &'static str,
    to: Resolved,
    phrases: Option<Phrases>,
}

fn place_of(side: &Resolved) -> DrawerPlace<'_> {
    DrawerPlace {
        drawer: &side.drawer,
        class: side.class,
    }
}

/// A live cable that can be retired: number, state, day, agent and memory.
type Live = (i64, String, String, String, i64);

impl Resolver<'_> {
    /// The live cables of the memory that join the two things with the kind.
    fn live_of_memory(&self, memory: i64, union: (i64, &str, i64)) -> Result<Vec<Live>> {
        let mut statement = self.conn.prepare(
            "SELECT id, state, said_on, agent, memory FROM cable WHERE memory = ?1 AND from_thing = ?2 AND kind = ?3 \
             AND to_thing = ?4 AND retired_at IS NULL ORDER BY id",
        )?;
        let (from, kind, to) = union;
        let rows = statement
            .query_map((memory, from, kind, to), |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// The live cables of the union that a memory said and that the caller may retire with a phrase: the ones the caller sees, from
    /// a memory of the same world as the memory of the order (the personal drawer does not cross, in either way), and never a paper.
    fn live_of_any_memory(&self, from: &Resolved, kind: &str, to: &Resolved) -> Result<Vec<Live>> {
        let mut statement = self.conn.prepare(
            "SELECT c.id, c.state, c.said_on, c.agent, c.memory, m.drawer, d.class FROM cable AS c \
             JOIN memory AS m ON m.id = c.memory JOIN drawer AS d ON d.id = m.drawer \
             WHERE c.from_thing = ?1 AND c.kind = ?2 AND c.to_thing = ?3 AND c.retired_at IS NULL ORDER BY c.id",
        )?;
        let rows = statement
            .query_map((from.id, kind, to.id), |row| {
                Ok((
                    (
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ),
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut live = Vec::new();
        for (cable, drawer, class) in rows {
            let Some(class) = DrawerClass::from_stored(&class) else {
                continue;
            };
            let memory = DrawerPlace {
                drawer: &drawer,
                class,
            };
            let row = MapRow::Cable {
                from: place_of(from),
                to: place_of(to),
                memory: Some(memory),
            };
            let same_world =
                (class == DrawerClass::Personal) == (self.class == DrawerClass::Personal);
            if same_world && map_reach(&self.viewer, &row) {
                live.push(cable);
            }
        }
        Ok(live)
    }

    /// Whether the union has a live cable of a paper.
    fn has_paper(&self, from: &Resolved, kind: &str, to: &Resolved) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM cable WHERE from_thing = ?1 AND kind = ?2 AND to_thing = ?3 AND paper IS NOT NULL \
             AND retired_at IS NULL)",
            (from.id, kind, to.id),
            |row| row.get(0),
        )?)
    }

    /// The refusal for a union that has nothing to retire. With a phrase it says that no memory can retire a cable of the union,
    /// and, only when the union has a cable of a paper, that nobody but the owner does. Without one it says the way with a phrase.
    fn nothing_to_retire(&self, memory: i64, union: &Union) -> Result<Error> {
        let label = format!(
            "{} | {} | {}",
            self.label(&union.from.name, &union.from.drawer),
            union.kind,
            self.label(&union.to.name, &union.to.drawer)
        );
        if union.phrases.is_none() {
            return Ok(Error::Refused(format!(
                "memory #{memory} has no live cable {label} to retire: a cable of another memory, of a paper or the other way round is not retired from here; if another memory said it and this one denies it, retire it with the phrase of this memory that denies it: --retire \"<from> | <cable kind> | <to> | <phrase>\""
            )));
        }
        let mut text = format!(
            "there is no live cable {label} that a memory can retire from memory #{memory}: a cable of another kind, the other way round or that you may not write is not retired from here"
        );
        if self.has_paper(&union.from, union.kind, &union.to)? {
            text.push_str(
                "; a cable of a paper is retired by no memory: ask the owner to retire it with `kioku admin`",
            );
        }
        Ok(Error::Refused(text))
    }

    /// The unions that the order retires, once each, with the phrases of the retirement that has them: a retirement with a phrase
    /// wins over one without, whatever their order. A phrase has to be in the memory and name each side.
    fn unions(&self, memory: &MemoryText, specs: &[RetireSpec]) -> Result<Vec<Union>> {
        let texts: Vec<&str> = specs
            .iter()
            .filter_map(|spec| spec.phrases.as_deref())
            .collect();
        let mut found = found_phrases(&texts, memory)?.into_iter();
        let mut unions: Vec<Union> = Vec::new();
        for spec in specs {
            let phrases = spec.phrases.as_ref().and_then(|_| found.next());
            let from = self.side(&spec.from)?;
            let to = self.side(&spec.to)?;
            if let Some(texts) = &phrases {
                self.name_the_sides((&from, &to), (&spec.from, &spec.to), texts)?;
            }
            let same = unions
                .iter_mut()
                .find(|one| one.from.id == from.id && one.kind == spec.kind && one.to.id == to.id);
            match same {
                Some(one) => {
                    if one.phrases.is_none() {
                        one.phrases = phrases;
                    }
                }
                None => unions.push(Union {
                    from,
                    kind: spec.kind,
                    to,
                    phrases,
                }),
            }
        }
        Ok(unions)
    }

    /// Retires, in the name of the caller, the cables of each union that the order names. The sides are looked for as the sides of
    /// a cable are, so nothing is made or given a kind; two unions that are the same things with the same kind are one; and a union
    /// with nothing to retire refuses the whole order.
    pub(crate) fn retire(&self, memory: &MemoryText, specs: &[RetireSpec]) -> Result<Retired> {
        let mut retired = Retired {
            cables: Vec::new(),
            sides: Vec::new(),
        };
        for union in self.unions(memory, specs)? {
            let Union {
                from,
                kind,
                to,
                phrases,
            } = &union;
            let live = match phrases {
                None => self.live_of_memory(memory.id, (from.id, kind, to.id))?,
                Some(_) => self.live_of_any_memory(from, kind, to)?,
            };
            if live.is_empty() {
                return Err(self.nothing_to_retire(memory.id, &union)?);
            }
            for (id, state, said_on, agent, origin) in live {
                let (first, second) = match phrases {
                    Some((first, second)) => (Some(first), second.as_ref()),
                    None => (None, None),
                };
                self.conn.execute(
                    "UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = ?1, retired_from = ?3, \
                     retired_phrase = ?4, retired_phrase2 = ?5 WHERE id = ?2 AND retired_at IS NULL",
                    (
                        &self.agent.name,
                        id,
                        first.map(|_| memory.id),
                        first,
                        second,
                    ),
                )?;
                retired.cables.push(RetiredCable {
                    from: self.label(&from.name, &from.drawer),
                    kind,
                    to: self.label(&to.name, &to.drawer),
                    state,
                    said_on,
                    agent,
                    denied_in: first.map(|_| origin),
                });
                for thing in [from.id, to.id] {
                    if !retired.sides.contains(&(origin, thing)) {
                        retired.sides.push((origin, thing));
                    }
                }
            }
        }
        Ok(retired)
    }
}
