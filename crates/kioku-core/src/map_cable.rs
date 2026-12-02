//! Saying a cable from a memory: the two things it joins, the phrase that the memory has for it, the cable itself and what it says
//! about the other states of the same union. Every part of the order that can fail is looked at before the cable is written, and
//! the cable is written by the same transaction as the rest of the order.

use crate::error::{Error, Result};
use crate::map_cable_other::OtherState;
use crate::map_cable_text::{CableSpec, MAX_PHRASE_LETTERS, Missing, named_in, split_phrases};
use crate::map_find::aliases_seen;
use crate::map_make::Clash;
use crate::map_name::{ThingRef, kind_list};
use crate::map_plain::plain;
use crate::map_reach::DrawerPlace;
use crate::map_resolve::{Mode, Resolved, Resolver};
use crate::render::escape_line;
use rusqlite::{Connection, ErrorCode};

/// The text of a memory, as the phrase of a cable is looked for in it, and its day.
pub(crate) struct MemoryText {
    pub(crate) id: i64,
    pub(crate) text: String,
    pub(crate) said_on: String,
}

impl MemoryText {
    pub(crate) fn read(conn: &Connection, id: i64) -> Result<Self> {
        let (title, body, said_on): (String, String, String) = conn.query_row(
            "SELECT title, body, substr(created_at, 1, 10) FROM memory WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(Self {
            id,
            text: format!("{title}\n{body}"),
            said_on,
        })
    }
}

/// A cable that a declaration said.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiredCable {
    /// The thing it leaves from, as the answers write it.
    pub from: String,
    /// Its kind.
    pub kind: &'static str,
    /// The thing it goes to, as the answers write it.
    pub to: String,
    /// Its state.
    pub state: &'static str,
    /// The day of the memory.
    pub said_on: String,
    /// Whether the memory had said it already, so that nothing was written.
    pub already: bool,
    /// The cables of the same union that are alive in another state, one for each state.
    pub others: Vec<OtherState>,
}

/// What saying the cables wrote: the cables, and the things on their sides, each once.
pub(crate) struct Written {
    pub(crate) cables: Vec<WiredCable>,
    pub(crate) sides: Vec<i64>,
}

impl Written {
    pub(crate) fn none() -> Self {
        Self {
            cables: Vec::new(),
            sides: Vec::new(),
        }
    }
}

fn by_database(error: rusqlite::Error) -> Error {
    if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) {
        return Error::Refused(
            "the cable is refused as it is written: check its two things, its kind and its state with kioku thing, and say it again"
                .to_owned(),
        );
    }
    Error::from(error)
}

fn missing_line(missing: &Missing, memory: i64) -> String {
    let (which, text) = match missing {
        Missing::First(text) | Missing::All(text) => ("phrase", text),
        Missing::Second(text) => ("second phrase", text),
    };
    format!(
        "the {which} '{}' is not in memory #{memory}: copy it as it is from the title or the text of the memory (`kioku show {memory}`)",
        escape_line(text)
    )
}

/// The phrase and the second phrase of each cable, found in the memory. A phrase that is too long is badly written; one that is
/// not in the memory is refused, and the refusal names each phrase that fails once and none of the good ones.
fn phrases(specs: &[CableSpec], memory: &MemoryText) -> Result<Vec<(String, Option<String>)>> {
    let mut found = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut too_long = None;
    for spec in specs {
        match split_phrases(&spec.phrases, &memory.text) {
            Ok((first, second)) => {
                if first.chars().count() > MAX_PHRASE_LETTERS {
                    too_long.get_or_insert("phrase");
                } else if second
                    .as_ref()
                    .is_some_and(|text| text.chars().count() > MAX_PHRASE_LETTERS)
                {
                    too_long.get_or_insert("second phrase");
                }
                found.push((first, second));
            }
            Err(missing) => {
                let line = missing_line(&missing, memory.id);
                if !lines.contains(&line) {
                    lines.push(line);
                }
            }
        }
    }
    if let Some(which) = too_long {
        return Err(Error::Usage(format!(
            "the {which} of a cable has at most {MAX_PHRASE_LETTERS} letters"
        )));
    }
    if lines.is_empty() {
        Ok(found)
    } else {
        Err(Error::Refused(lines.join("; ")))
    }
}

fn itself(side: &Resolved) -> String {
    format!(
        "'{}' cannot be joined with itself: both sides are the same thing, even when one of them is written with another name",
        escape_line(&side.name)
    )
}

impl Resolver<'_> {
    /// A thing as the answers write it: its name, with `@<drawer>` when it is not in the drawer of the memory.
    pub(crate) fn label(&self, name: &str, drawer: &str) -> String {
        if drawer == self.drawer {
            escape_line(name)
        } else {
            format!("{}@{drawer}", escape_line(name))
        }
    }

    /// The thing that a side of a cable or of a retirement stands for: it exists, or the answer says how to name it in the order.
    pub(crate) fn side(&self, target: &ThingRef) -> Result<Resolved> {
        if let Some(found) = self.search(target, Mode::Side)? {
            return Ok(found);
        }
        let thing = &target.thing;
        self.refuse_merged(
            &self.here_and_home(),
            (&thing.plain, Clash::written(thing.kind)),
            (&thing.name, "used"),
        )?;
        Err(Error::Refused(format!(
            "'{}' is not a thing yet and a cable never makes one: name it with --thing in the same order, as <name>:<kind> (the kinds are: {})",
            escape_line(&thing.name),
            kind_list()
        )))
    }

    /// The plain names by which a thing is named in a phrase: its own and its aliases that the caller may know.
    fn names_of(&self, side: &Resolved) -> Result<Vec<String>> {
        let place = DrawerPlace {
            drawer: &side.drawer,
            class: side.class,
        };
        let mut names = vec![side.plain.clone()];
        for (_, own) in aliases_seen(self.conn, &self.viewer, (side.id, place), None)? {
            names.push(own);
        }
        Ok(names)
    }

    /// Refuses a cable whose phrases do not name each of its sides as a whole word, each phrase looked at on its own.
    fn name_the_sides(
        &self,
        (from, to): (&Resolved, &Resolved),
        spec: &CableSpec,
        (first, second): &(String, Option<String>),
    ) -> Result<()> {
        let mut texts = vec![plain(first)];
        texts.extend(second.as_deref().map(plain));
        let mut failing = Vec::new();
        for (side, typed) in [(from, &spec.from), (to, &spec.to)] {
            let called = self.names_of(side)?;
            let spoken = texts
                .iter()
                .any(|text| called.iter().any(|name| named_in(name, text)));
            if !spoken {
                failing.push(escape_line(&typed.thing.name));
            }
        }
        if failing.is_empty() {
            return Ok(());
        }
        let list = failing
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(" and ");
        let aliases = failing
            .iter()
            .map(|name| format!("--alias \"<name that the memory uses> = {name}\""))
            .collect::<Vec<_>>()
            .join(" or ");
        Err(Error::Refused(format!(
            "the phrase does not name {list} as a whole word, by its name or by an alias, without counting capitals or accents: copy a second phrase that names it (the cable then ends with | <phrase> | <second phrase>), or give the name that the memory uses as an alias with {aliases}"
        )))
    }

    fn put_cable(
        &self,
        memory: &MemoryText,
        spec: &CableSpec,
        (from, to): (&Resolved, &Resolved),
        (first, second): &(String, Option<String>),
    ) -> Result<WiredCable> {
        let there: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM cable WHERE from_thing = ?1 AND kind = ?2 AND to_thing = ?3 AND state = ?4 \
             AND memory = ?5 AND agent = ?6 AND retired_at IS NULL)",
            (from.id, spec.kind, to.id, spec.state, memory.id, &self.agent.name),
            |row| row.get(0),
        )?;
        if !there {
            self.conn
                .execute(
                    "INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, phrase2, said_on, agent) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    (
                        from.id,
                        spec.kind,
                        to.id,
                        spec.state,
                        memory.id,
                        first,
                        second,
                        &memory.said_on,
                        &self.agent.name,
                    ),
                )
                .map_err(by_database)?;
        }
        Ok(WiredCable {
            from: self.label(&from.name, &from.drawer),
            kind: spec.kind,
            to: self.label(&to.name, &to.drawer),
            state: spec.state,
            said_on: memory.said_on.clone(),
            already: there,
            others: self.other_states((from, to), spec.kind, spec.state)?,
        })
    }

    /// Says the cables of the order: finds the phrases, then the sides of each cable, and writes the ones that were not said by
    /// the same agent from the same memory.
    pub(crate) fn write_cables(&self, memory: &MemoryText, specs: &[CableSpec]) -> Result<Written> {
        let said = phrases(specs, memory)?;
        let mut written = Written::none();
        for (spec, texts) in specs.iter().zip(&said) {
            let from = self.side(&spec.from)?;
            let to = self.side(&spec.to)?;
            if from.id == to.id {
                return Err(Error::Refused(itself(&from)));
            }
            self.name_the_sides((&from, &to), spec, texts)?;
            written
                .cables
                .push(self.put_cable(memory, spec, (&from, &to), texts)?);
            for id in [from.id, to.id] {
                if !written.sides.contains(&id) {
                    written.sides.push(id);
                }
            }
        }
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::ffi;

    #[test]
    fn a_cable_that_the_store_refuses_gets_a_plain_refusal_with_no_raw_text() {
        let raw = rusqlite::Error::SqliteFailure(
            ffi::Error {
                code: ErrorCode::ConstraintViolation,
                extended_code: ffi::SQLITE_CONSTRAINT,
            },
            Some("CHECK constraint failed: cable_x".to_owned()),
        );
        match by_database(raw) {
            Error::Refused(text) => {
                assert!(!text.to_lowercase().contains("database"), "{text}");
                assert!(!text.contains("constraint"), "{text}");
                assert!(text.contains("cable is refused"), "{text}");
            }
            other => panic!("not a refusal: {other:?}"),
        }
    }
}
