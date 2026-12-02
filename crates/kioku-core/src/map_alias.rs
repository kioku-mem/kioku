//! Giving another name to a thing, from a memory. The program looks before the database does, so that a refusal can say which
//! other thing has the name, and only a thing that the caller sees is named.

use crate::error::{Error, Result};
use crate::map_find::{alias_seen, find_things};
use crate::map_name::AliasSpec;
use crate::map_reach::{DrawerClass, DrawerPlace};
use crate::map_reject::thing_label;
use crate::map_resolve::{Mode, Resolver};
use crate::render::escape_line;
use rusqlite::ErrorCode;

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
    /// not made.
    pub(crate) fn give_alias(&self, memory: i64, spec: &AliasSpec) -> Result<Given> {
        let typed = &spec.target.thing.name;
        let Some(target) = self.search(&spec.target, Mode::Alias)? else {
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
        let place = DrawerPlace {
            drawer: &target.drawer,
            class: target.class,
        };
        if target.plain == spec.plain
            || alias_seen(self.conn, &self.viewer, (target.id, place), &spec.plain)?.is_some()
        {
            return Ok(given);
        }
        self.refuse_taken(&spec.alias, &spec.plain, (target.id, &target.drawer))?;
        let written = self.conn.execute(
            "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (?1, ?2, ?3, ?4, ?5)",
            (target.id, &spec.alias, &spec.plain, memory, &self.agent.name),
        );
        written.map_err(|error| rejected_by_database(error, &spec.alias))?;
        Ok(Given {
            already: false,
            ..given
        })
    }

    /// Refuses an alias that is already the name, or an alias that counts, of another live thing of the drawer of its thing, of
    /// the drawer of the memory or of `home` when the caller sees it.
    fn refuse_taken(&self, alias: &str, plain: &str, (thing, drawer): (i64, &str)) -> Result<()> {
        let home = DrawerPlace {
            drawer: &self.home,
            class: DrawerClass::Home,
        };
        let mut drawers = vec![drawer, self.drawer];
        if self.viewer.sees(home) {
            drawers.push(&self.home);
        }
        let others = find_things(self.conn, &self.viewer, &drawers, plain, None)?;
        match others.iter().find(|other| other.id != thing) {
            Some(other) => Err(Error::Refused(format!(
                "'{}' is already the name or an alias of {}; if they are the same thing, ask the owner to merge them",
                escape_line(alias),
                thing_label(other, None)
            ))),
            None => Ok(()),
        }
    }
}
