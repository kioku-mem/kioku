//! Making a thing, and giving a kind to one that has none, for a memory kept in a drawer. A thing that was merged into another
//! keeps its name and its kind taken, so what clashes with it is refused with the way forward and never reaches the database.

use crate::error::{Error, Result};
use crate::map_find::{FoundThing, drawer_class};
use crate::map_name::ThingName;
use crate::map_reach::{DrawerClass, DrawerPlace};
use crate::map_reject::{several_things, thing_label};
use crate::map_resolve::{How, Mode, Resolved, Resolver, resolved};
use crate::render::escape_line;
use rusqlite::OptionalExtension;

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
        let hits = self.find(&[self.drawer], thing, None)?;
        let mut bare: Vec<FoundThing> = hits.into_iter().filter(|hit| hit.kind.is_none()).collect();
        if bare.len() > 1 {
            return Err(several_things(&thing.name, &bare, None, Some(self.drawer)));
        }
        let Some(one) = bare.pop() else {
            return Ok(None);
        };
        if mode == Mode::Alias {
            return Ok(Some(resolved(one, How::Used)));
        }
        self.refuse_merged(&one.drawer, &one.plain, Some(kind), &thing.name)?;
        self.conn.execute(
            "UPDATE thing SET kind = ?1 WHERE id = ?2 AND kind IS NULL",
            (kind, one.id),
        )?;
        Ok(Some(Resolved {
            kind: Some(kind.to_owned()),
            ..resolved(one, How::Adopted)
        }))
    }

    /// Refuses to make or to give a kind to what clashes with a thing that was merged into another: it keeps its name and kind.
    fn refuse_merged(
        &self,
        drawer: &str,
        plain: &str,
        kind: Option<&str>,
        typed: &str,
    ) -> Result<()> {
        let merged: Option<i64> = self
            .conn
            .query_row(
                "SELECT merged_into FROM thing WHERE drawer = ?1 AND plain = ?2 AND ifnull(kind, '') = ifnull(?3, '') \
                 AND merged_into IS NOT NULL",
                (drawer, plain, kind),
                |row| row.get(0),
            )
            .optional()?;
        let Some(into) = merged else {
            return Ok(());
        };
        let stays = self.live_end(into)?.map_or_else(String::new, |found| {
            format!("; the one that stays is {}", thing_label(&found, None))
        });
        Err(Error::Refused(format!(
            "'{}' was merged into another thing and cannot be made again{stays}",
            escape_line(typed)
        )))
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
            let named = class != DrawerClass::Personal && self.viewer.sees(place);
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
    /// name said.
    pub(crate) fn create(&self, thing: &ThingName) -> Result<Resolved> {
        self.refuse_merged(self.drawer, &thing.plain, thing.kind, &thing.name)?;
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
