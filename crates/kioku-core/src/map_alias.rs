//! Giving another name to a thing, from a memory. The program looks before the database does, so that a refusal can say which
//! other thing has the name, and only a thing that the caller sees is named.

use crate::error::{Error, Result};
use crate::map_find::{FoundThing, drawer_class};
use crate::map_name::AliasSpec;
use crate::map_reach::{DrawerClass, DrawerPlace};
use crate::map_reject::thing_label;
use crate::map_resolve::{Mode, Resolver};
use crate::render::escape_line;
use rusqlite::{ErrorCode, OptionalExtension};

/// What giving an alias came to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Given {
    /// The other name, as it was written.
    pub alias: String,
    /// The name of the thing, as it is stored.
    pub thing: String,
    /// Whether the thing had the name already, so that nothing was written.
    pub already: bool,
}

fn rejected_by_database(error: rusqlite::Error, alias: &str) -> Error {
    if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) {
        return Error::Refused(format!(
            "the alias '{}' cannot be given to that thing; choose another name",
            escape_line(alias)
        ));
    }
    Error::from(error)
}

/// The refusal for an alias that a personal memory gives to what is not personal.
pub(crate) fn personal_rule() -> Error {
    Error::Refused(
        "an alias that a personal memory gives is for a personal thing: say it from a memory of the drawer of the thing"
            .to_owned(),
    )
}

impl Resolver<'_> {
    /// Gives the alias to the thing it names, in the name of the caller and from `memory`; a thing that does not exist is
    /// not made. When the thing is not found and `wait` is true, nothing is said and nothing is given: the thing may be the name
    /// that another alias of the same order gives.
    pub(crate) fn give_alias(
        &self,
        memory: i64,
        spec: &AliasSpec,
        wait: bool,
    ) -> Result<Option<Given>> {
        let typed = &spec.target.thing.name;
        let Some(target) = self.search(&spec.target, Mode::Alias)? else {
            if wait {
                return Ok(None);
            }
            return Err(Error::Refused(format!(
                "there is no thing '{}' to give the alias '{}' to; name it with --thing in the same order, or say one that exists",
                escape_line(typed),
                escape_line(&spec.alias)
            )));
        };
        if self.class == DrawerClass::Personal && target.class != DrawerClass::Personal {
            return Err(personal_rule());
        }
        let given = Given {
            alias: spec.alias.clone(),
            thing: target.name.clone(),
            already: true,
        };
        let present: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM thing_alias WHERE thing = ?1 AND plain = ?2)",
            (target.id, &spec.plain),
            |row| row.get(0),
        )?;
        if target.plain == spec.plain || present {
            return Ok(Some(given));
        }
        self.refuse_taken(&spec.alias, &spec.plain, (target.id, &target.drawer))?;
        let written = self.conn.execute(
            "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (?1, ?2, ?3, ?4, ?5)",
            (target.id, &spec.alias, &spec.plain, memory, &self.agent.name),
        );
        written.map_err(|error| rejected_by_database(error, &spec.alias))?;
        Ok(Some(Given {
            already: false,
            ..given
        }))
    }

    /// Refuses an alias that is already the name, or an alias, of another live thing of the drawer of its thing, of the drawer of
    /// the memory or of `home` when the caller sees it. It looks at the rows as the database does, whoever gave the alias, except
    /// an alias that a personal memory gave when this memory is not personal; the refusal names the other thing and nothing of the
    /// alias that it has.
    fn refuse_taken(&self, alias: &str, plain: &str, (thing, drawer): (i64, &str)) -> Result<()> {
        let home = DrawerPlace {
            drawer: &self.home,
            class: DrawerClass::Home,
        };
        let at_home = if self.viewer.sees(home) {
            self.home.as_str()
        } else {
            drawer
        };
        let personal = self.class == DrawerClass::Personal;
        let other: Option<(i64, String, Option<String>, String)> = self
            .conn
            .query_row(
                "SELECT t.id, t.name, t.kind, t.drawer FROM thing AS t \
                 WHERE t.id <> ?1 AND t.merged_into IS NULL AND t.drawer IN (?2, ?3, ?4) \
                 AND (t.plain = ?5 OR EXISTS (SELECT 1 FROM thing_alias AS x \
                      LEFT JOIN memory AS xm ON xm.id = x.memory LEFT JOIN drawer AS xd ON xd.id = xm.drawer \
                      WHERE x.thing = t.id AND x.plain = ?5 AND (xd.class IS NOT 'personal' OR ?6))) \
                 ORDER BY (t.plain = ?5) DESC, t.id LIMIT 1",
                (thing, drawer, self.drawer, at_home, plain, personal),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((id, name, kind, other_drawer)) = other else {
            return Ok(());
        };
        let class = drawer_class(self.conn, &other_drawer)?.unwrap_or(DrawerClass::Repo);
        let found = FoundThing {
            id,
            drawer: other_drawer,
            class,
            name,
            plain: plain.to_owned(),
            kind,
            via: None,
        };
        Err(Error::Refused(format!(
            "'{}' is already the name or an alias of {}; if they are the same thing, ask the owner to merge them",
            escape_line(alias),
            thing_label(&found, None)
        )))
    }
}
