//! Finding the thing that a name stands for, for a memory kept in a drawer, and making it when it does not exist. The search
//! goes through the places in a fixed order and stops at the first that decides; each place is one call of the finder.

use crate::agent::AgentInfo;
use crate::error::{Error, Result};
use crate::map_alias::personal_rule;
use crate::map_find::{FoundThing, Kinds, drawer_class, find_kinds, find_things};
use crate::map_make::Clash;
use crate::map_name::{ThingName, ThingRef};
use crate::map_reach::{DrawerClass, DrawerPlace, MapViewer};
use crate::map_reject::{drawers_named, several_things, unknown_drawer};
use crate::render::escape_line;
use rusqlite::{Connection, OptionalExtension};

/// What was done with a thing that a name stood for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum How {
    /// The thing did not exist and was made.
    New,
    /// The thing existed and was used.
    Used,
    /// A thing without a kind took the kind of the name.
    Adopted,
}

impl How {
    /// The word that the answers say.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Used => "used",
            Self::Adopted => "adopted",
        }
    }
}

/// A thing that a name stood for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resolved {
    /// The number of the thing.
    pub id: i64,
    /// Its name as it is stored.
    pub name: String,
    /// Its plain form.
    pub plain: String,
    /// Its kind.
    pub kind: Option<String>,
    /// Its drawer.
    pub drawer: String,
    /// Its drawer's class.
    pub class: DrawerClass,
    /// What was done with it.
    pub how: How,
    /// The alias by which it was found, if it was found by one.
    pub via: Option<String>,
}

/// How a name is searched.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Mode {
    /// The name of a thing that a memory talks about; `here` asks to make the thing in the drawer of the memory.
    Declare { here: bool },
    /// The thing that an alias is given to: it is looked for the same way, and never made or changed.
    Alias,
    /// A side of a cable, or of a retirement: it is looked for the same way as a declared name, and never made or changed. A
    /// kind that is written only filters, so a thing without a kind is not given one.
    Side,
}

/// Who searches, from which memory.
pub(crate) struct Resolver<'a> {
    pub(crate) conn: &'a Connection,
    pub(crate) agent: &'a AgentInfo,
    pub(crate) viewer: MapViewer<'a>,
    /// The drawer of the memory.
    pub(crate) drawer: &'a str,
    pub(crate) class: DrawerClass,
    pub(crate) home: String,
}

pub(crate) fn resolved(found: FoundThing, how: How) -> Resolved {
    Resolved {
        id: found.id,
        name: found.name,
        plain: found.plain,
        kind: found.kind,
        drawer: found.drawer,
        class: found.class,
        how,
        via: found.via,
    }
}

impl Resolver<'_> {
    pub(crate) fn find(
        &self,
        drawers: &[&str],
        thing: &ThingName,
        kind: Option<&str>,
    ) -> Result<Vec<FoundThing>> {
        find_things(self.conn, &self.viewer, drawers, &thing.plain, kind)
    }

    /// The same finder for the kinds that are asked for: for adopting, only the things that have no kind.
    pub(crate) fn find_kinds(
        &self,
        drawers: &[&str],
        thing: &ThingName,
        kinds: Kinds<'_>,
    ) -> Result<Vec<FoundThing>> {
        find_kinds(self.conn, &self.viewer, drawers, &thing.plain, kinds)
    }

    /// One thing is the answer, none leaves the search going, and several are refused.
    pub(crate) fn pick(
        &self,
        thing: &ThingName,
        mut found: Vec<FoundThing>,
    ) -> Result<Option<Resolved>> {
        match found.len() {
            0 => Ok(None),
            1 => Ok(found.pop().map(|one| resolved(one, How::Used))),
            _ => Err(several_things(
                &thing.name,
                &found,
                thing.kind,
                Some(self.drawer),
            )),
        }
    }

    /// The drawer that `@` names, with its class: seen by the viewer, and personal only for a personal memory.
    fn named_drawer(&self, typed: &str) -> Result<Option<(String, DrawerClass)>> {
        let id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM drawer WHERE class <> 'system' AND (id = ?1 \
                 OR id = (SELECT drawer FROM drawer_alias WHERE alias = ?1))",
                [typed],
                |row| row.get(0),
            )
            .optional()?;
        let Some(id) = id else {
            return Ok(None);
        };
        let Some(class) = drawer_class(self.conn, &id)? else {
            return Ok(None);
        };
        let allowed = class != DrawerClass::Personal || self.class == DrawerClass::Personal;
        let place = DrawerPlace { drawer: &id, class };
        let seen = allowed && self.viewer.sees(place);
        Ok(seen.then_some((id, class)))
    }

    /// Whether an alias is being given from a personal memory: it is for a personal thing, so what is found outside the personal
    /// drawer is answered with the personal rule, one thing or several, and never named.
    fn personal_alias(&self, mode: Mode) -> bool {
        mode == Mode::Alias && self.class == DrawerClass::Personal
    }

    fn in_named_drawer(&self, thing: &ThingName, typed: &str, mode: Mode) -> Result<Resolved> {
        let Some((drawer, class)) = self.named_drawer(typed)? else {
            return Err(unknown_drawer(self.conn, &self.viewer, typed)?);
        };
        let found = self.find(&[drawer.as_str()], thing, thing.kind)?;
        let outside = class != DrawerClass::Personal && self.personal_alias(mode);
        if outside && (!found.is_empty() || self.merged_named(&drawer, thing)?) {
            return Err(personal_rule());
        }
        if let Some(one) = self.pick(thing, found)? {
            return Ok(one);
        }
        self.refuse_merged(
            &[drawer.as_str()],
            (&thing.plain, Clash::written(thing.kind)),
            (&thing.name, "used"),
        )?;
        Err(Error::Refused(format!(
            "there is no thing '{}' in the drawer {drawer}; a thing named with @ is never made",
            escape_line(&thing.name)
        )))
    }

    /// The things of the other drawers that the viewer sees, besides the one of the memory and `home`.
    fn elsewhere(&self, thing: &ThingName) -> Result<Vec<FoundThing>> {
        let named = drawers_named(self.conn, &self.viewer)?;
        let others: Vec<&str> = named
            .iter()
            .map(String::as_str)
            .filter(|id| *id != self.drawer && *id != self.home)
            .collect();
        self.find(&others, thing, thing.kind)
    }

    pub(crate) fn sees_home(&self) -> bool {
        self.drawer != self.home
            && self.viewer.sees(DrawerPlace {
                drawer: &self.home,
                class: DrawerClass::Home,
            })
    }

    /// The home and the other drawers, when the name is not in the drawer of the memory.
    fn abroad(&self, thing: &ThingName, mode: Mode) -> Result<Option<Resolved>> {
        let here = mode == Mode::Declare { here: true };
        if here && thing.kind.is_some() {
            return Ok(None);
        }
        let at_home = if self.sees_home() {
            self.find(&[self.home.as_str()], thing, thing.kind)?
        } else {
            Vec::new()
        };
        if !here && !at_home.is_empty() {
            if self.personal_alias(mode) {
                return Err(personal_rule());
            }
            return self.pick(thing, at_home);
        }
        let mut places = at_home;
        places.extend(self.elsewhere(thing)?);
        if places.is_empty() {
            return Ok(None);
        }
        if self.personal_alias(mode) {
            return Err(personal_rule());
        }
        Err(Self::say_places(
            thing,
            &places,
            mode,
            self.merged_here(thing)?,
        ))
    }

    fn say_places(
        thing: &ThingName,
        places: &[FoundThing],
        mode: Mode,
        merged_here: bool,
    ) -> Error {
        let list = places
            .iter()
            .map(|place| {
                let alone = places
                    .iter()
                    .filter(|other| other.drawer == place.drawer)
                    .count()
                    == 1;
                let kind = place.kind.as_deref().filter(|_| !alone);
                spelled(&place.name, kind, &place.drawer)
            })
            .collect::<Vec<_>>()
            .join("; ");
        let typed = escape_line(&thing.name);
        Error::Refused(match mode {
            Mode::Declare { here: true } => format!(
                "'{typed}' needs a kind with --here: it exists in another drawer ({list}); say it with its kind to make another one here"
            ),
            Mode::Declare { here: false } if merged_here => format!(
                "'{typed}' is not in this drawer: it is in another ({list}); say the one you mean with <name>@<drawer>; a thing with that name and kind was merged in this drawer, so it is not made again here"
            ),
            Mode::Declare { here: false } => format!(
                "'{typed}' is not in this drawer: it is in another ({list}); say the one you mean with <name>@<drawer>, or add --here, with its kind, to make another one here"
            ),
            Mode::Alias | Mode::Side => format!(
                "'{typed}' is not in this drawer: it is in another ({list}); say the one you mean with <name>@<drawer>"
            ),
        })
    }

    /// The thing that a name stands for: `Ok(None)` when nothing in any place that the search looks at is called so.
    pub(crate) fn search(&self, target: &ThingRef, mode: Mode) -> Result<Option<Resolved>> {
        let thing = &target.thing;
        if let Some(typed) = &target.drawer {
            return self.in_named_drawer(thing, typed, mode).map(Some);
        }
        let here = self.find(&[self.drawer], thing, thing.kind)?;
        if let Some(found) = self.pick(thing, here)? {
            return Ok(Some(found));
        }
        if let Some(kind) = thing.kind
            && mode != Mode::Side
            && let Some(found) = self.adopt(thing, kind, mode)?
        {
            return Ok(Some(found));
        }
        self.abroad(thing, mode)
    }
}

/// How a thing of another drawer is written to name it: `<name>@<drawer>`, with its kind when its drawer holds several
/// things of that name.
fn spelled(name: &str, kind: Option<&str>, drawer: &str) -> String {
    match kind {
        Some(kind) => format!("{}:{kind}@{drawer}", escape_line(name)),
        None => format!("{}@{drawer}", escape_line(name)),
    }
}
