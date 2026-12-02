//! Making a thing, and giving a kind to one that has none, for a memory kept in a drawer. A thing that was merged into another
//! keeps its name and its kind taken, so what clashes with it is refused with the way forward and never reaches the database.

use crate::error::{Error, Result};
use crate::map_find::{FoundThing, Kinds, drawer_class};
use crate::map_name::ThingName;
use crate::map_reach::{DrawerPlace, MapRow, map_reach};
use crate::map_reject::{several_things, thing_label};
use crate::map_resolve::{How, Mode, Resolved, Resolver, resolved};
use crate::render::escape_line;
use rusqlite::OptionalExtension;

/// Which merged things a name clashes with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Clash<'a> {
    /// Those with this kind, or with none.
    Kind(Option<&'a str>),
    /// Those of any kind.
    Any,
}

impl<'a> Clash<'a> {
    /// What a name that is only looked for clashes with: its kind when it was written, else any kind.
    pub(crate) fn written(kind: Option<&'a str>) -> Self {
        kind.map_or(Self::Any, |kind| Self::Kind(Some(kind)))
    }
}

/// The columns of a thing that a merge is followed by: its drawer, name, plain form, kind and the thing it was merged into.
type MergedRow = (String, String, String, Option<String>, Option<i64>);

impl Resolver<'_> {
    /// Gives a kind to the thing without one that the name stands for in the drawer of the memory.
    pub(crate) fn adopt(
        &self,
        thing: &ThingName,
        kind: &str,
        mode: Mode,
    ) -> Result<Option<Resolved>> {
        let mut bare = self.find_kinds(&[self.drawer], thing, Kinds::Bare)?;
        if bare.len() > 1 {
            return Err(several_things(&thing.name, &bare, None, Some(self.drawer)));
        }
        let Some(one) = bare.pop() else {
            return Ok(None);
        };
        if mode == Mode::Alias {
            return Err(Self::without_kind(thing, kind));
        }
        self.refuse_merged(
            &[one.drawer.as_str()],
            (&one.plain, Clash::Kind(Some(kind))),
            (&thing.name, "made again"),
        )?;
        self.refuse_taken_kind(&one, kind, &thing.name)?;
        self.conn.execute(
            "UPDATE thing SET kind = ?1 WHERE id = ?2 AND kind IS NULL",
            (kind, one.id),
        )?;
        Ok(Some(Resolved {
            kind: Some(kind.to_owned()),
            ..resolved(one, How::Adopted)
        }))
    }

    /// The refusal for an alias that names with a kind a thing that has none: it is never made or adopted by an alias.
    fn without_kind(thing: &ThingName, kind: &str) -> Error {
        let typed = escape_line(&thing.name);
        Error::Refused(format!(
            "'{typed}' is a thing with no kind in this drawer, so an alias cannot name it as {typed}:{kind}; name it without a kind, \
             give it the kind with --thing {typed}:{kind} (that counts in the same order), or say the one of another drawer with <name>@<drawer>"
        ))
    }

    /// Refuses to give a kind to a thing without one when another live thing of its drawer has its name and that kind: they would
    /// be two things with one name, and only the owner says whether they are the same.
    fn refuse_taken_kind(&self, one: &FoundThing, kind: &str, typed: &str) -> Result<()> {
        let live: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT name, kind FROM thing WHERE drawer = ?1 AND plain = ?2 AND kind = ?3 \
                 AND merged_into IS NULL AND id <> ?4 LIMIT 1",
                (&one.drawer, &one.plain, kind, one.id),
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((name, other_kind)) = live else {
            return Ok(());
        };
        let other = FoundThing {
            name,
            kind: other_kind,
            ..one.clone()
        };
        Err(Error::Refused(format!(
            "'{}' is a thing with no kind and cannot take the kind {kind}: {} already has that name and kind in this drawer; if they \
             are the same thing, ask the owner to merge them",
            escape_line(typed),
            thing_label(&other, Some(self.drawer))
        )))
    }

    /// The thing that the first thing merged with this name and kind in a drawer was merged into, when there is one.
    pub(crate) fn merged_in(
        &self,
        drawer: &str,
        plain: &str,
        clash: Clash<'_>,
    ) -> Result<Option<i64>> {
        let (any, kind) = match clash {
            Clash::Kind(kind) => (false, kind),
            Clash::Any => (true, None),
        };
        Ok(self
            .conn
            .query_row(
                "SELECT merged_into FROM thing WHERE drawer = ?1 AND plain = ?2 AND merged_into IS NOT NULL \
                 AND (?3 OR ifnull(kind, '') = ifnull(?4, '')) ORDER BY id LIMIT 1",
                (drawer, plain, any, kind),
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Whether `drawer` has a thing merged with the name that was written (and its kind, when it was written).
    pub(crate) fn merged_named(&self, drawer: &str, thing: &ThingName) -> Result<bool> {
        let clash = Clash::written(thing.kind);
        Ok(self.merged_in(drawer, &thing.plain, clash)?.is_some())
    }

    /// Whether the drawer of the memory has a thing merged with the name and the kind of a name that was written with a kind: it is
    /// not made again here, so no answer may advise to make it.
    pub(crate) fn merged_here(&self, thing: &ThingName) -> Result<bool> {
        let clash = Clash::Kind(thing.kind);
        Ok(thing.kind.is_some() && self.merged_in(self.drawer, &thing.plain, clash)?.is_some())
    }

    /// Refuses a name that clashes with a thing that was merged into another, in any of the drawers: that thing keeps its name and
    /// its kind, so the name is neither made again nor used, and the answer says the one that stays when the caller sees it.
    pub(crate) fn refuse_merged(
        &self,
        drawers: &[&str],
        (plain, clash): (&str, Clash<'_>),
        (typed, action): (&str, &str),
    ) -> Result<()> {
        for drawer in drawers {
            let merged = self.merged_in(drawer, plain, clash)?;
            let Some(into) = merged else {
                continue;
            };
            let stays = self.live_end(into)?.map_or_else(String::new, |found| {
                format!("; the one that stays is {}", thing_label(&found, None))
            });
            return Err(Error::Refused(format!(
                "'{}' was merged into another thing and cannot be {action}{stays}",
                escape_line(typed)
            )));
        }
        Ok(())
    }

    /// The drawer of the memory and, when the caller sees it, `home`: where a name that is made would clash.
    pub(crate) fn here_and_home(&self) -> Vec<&str> {
        let mut places = vec![self.drawer];
        if self.sees_home() {
            places.push(self.home.as_str());
        }
        places
    }

    /// The live thing at the end of a merge, when the viewer sees it and it is not personal.
    fn live_end(&self, mut id: i64) -> Result<Option<FoundThing>> {
        for _ in 0..64 {
            let row: Option<MergedRow> = self
                .conn
                .query_row(
                    "SELECT drawer, name, plain, kind, merged_into FROM thing WHERE id = ?1",
                    [id],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    },
                )
                .optional()?;
            let Some((drawer, name, plain, kind, next)) = row else {
                return Ok(None);
            };
            if let Some(next) = next {
                id = next;
                continue;
            }
            let Some(class) = drawer_class(self.conn, &drawer)? else {
                return Ok(None);
            };
            let place = DrawerPlace {
                drawer: &drawer,
                class,
            };
            let named = map_reach(&self.viewer, &MapRow::Thing { place });
            return Ok(named.then_some(FoundThing {
                id,
                drawer,
                class,
                name,
                plain,
                kind,
                via: None,
            }));
        }
        Ok(None)
    }

    /// Makes the thing in the drawer of the memory, in the name of whoever declares. A kind is not invented: `kind` is what the
    /// name said. A thing merged in `home` is not of this drawer, so with `here` only the merges of this drawer clash.
    pub(crate) fn create(&self, thing: &ThingName, here: bool) -> Result<Resolved> {
        let places = if here {
            vec![self.drawer]
        } else {
            self.here_and_home()
        };
        self.refuse_merged(
            &places,
            (&thing.plain, Clash::Kind(thing.kind)),
            (&thing.name, "made again"),
        )?;
        self.conn.execute(
            "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                self.drawer,
                &thing.name,
                &thing.plain,
                thing.kind,
                &self.agent.name,
            ),
        )?;
        Ok(Resolved {
            id: self.conn.last_insert_rowid(),
            name: thing.name.clone(),
            plain: thing.plain.clone(),
            kind: thing.kind.map(str::to_owned),
            drawer: self.drawer.to_owned(),
            class: self.class,
            how: How::New,
            via: None,
        })
    }
}
