//! The mention of a thing by a memory, in the three ways it is written: said by hand with `--thing`, held by a cable that has the
//! thing on one of its sides, and retired when the only cable that held it is retired. Who said a mention does not change.

use crate::error::Result;
use crate::map_resolve::Resolver;
use rusqlite::OptionalExtension;
use std::fmt::Write as _;

impl Resolver<'_> {
    /// The row of the mention of a thing by a memory, if there is one: whether it is only of a cable and whether it was retired.
    fn mention_row(&self, memory: i64, thing: i64) -> Result<Option<(bool, bool)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT by_cable, retired_at IS NOT NULL FROM mention WHERE memory = ?1 AND thing = ?2",
                (memory, thing),
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    /// The memory talks about the thing because the caller said so: a mention that a cable held is now said by hand and a
    /// retired one comes back said by hand. Both keep the agent that said them first.
    pub(crate) fn mention(&self, memory: i64, thing: i64) -> Result<()> {
        match self.mention_row(memory, thing)? {
            None => {
                self.conn.execute(
                    "INSERT INTO mention (memory, thing, agent) VALUES (?1, ?2, ?3)",
                    (memory, thing, &self.agent.name),
                )?;
            }
            Some((_, true)) => {
                self.conn.execute(
                    "UPDATE mention SET retired_at = NULL, retired_by = NULL, by_cable = 0 WHERE memory = ?1 AND thing = ?2",
                    (memory, thing),
                )?;
            }
            Some((true, false)) => {
                self.conn.execute(
                    "UPDATE mention SET by_cable = 0 WHERE memory = ?1 AND thing = ?2",
                    (memory, thing),
                )?;
            }
            Some((false, false)) => {}
        }
        Ok(())
    }

    /// The memory talks about the thing because a cable has it on a side: a mention that is not there is made, a retired one
    /// comes back, and one that is alive stays as it is.
    pub(crate) fn mention_by_cable(&self, memory: i64, thing: i64) -> Result<()> {
        match self.mention_row(memory, thing)? {
            None => {
                self.conn.execute(
                    "INSERT INTO mention (memory, thing, agent, by_cable) VALUES (?1, ?2, ?3, 1)",
                    (memory, thing, &self.agent.name),
                )?;
            }
            Some((_, true)) => {
                self.conn.execute(
                    "UPDATE mention SET retired_at = NULL, retired_by = NULL WHERE memory = ?1 AND thing = ?2",
                    (memory, thing),
                )?;
            }
            Some((_, false)) => {}
        }
        Ok(())
    }

    /// Retires, in the name of the caller, the mentions that only a cable held and that no live cable of their memory holds now.
    /// `held` has the memory and the thing of each mention to look at. Each is said as the answers write a thing, and, when its
    /// memory is not `memory` (the memory of the order), with that memory after a bar.
    pub(crate) fn retire_unheld_mentions(
        &self,
        memory: i64,
        held: &[(i64, i64)],
    ) -> Result<Vec<String>> {
        let mut retired = Vec::new();
        for (origin, thing) in held {
            let alive: bool = self.conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM cable WHERE memory = ?1 AND retired_at IS NULL \
                 AND (from_thing = ?2 OR to_thing = ?2))",
                (origin, thing),
                |row| row.get(0),
            )?;
            if alive {
                continue;
            }
            let changed = self.conn.execute(
                "UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = ?3 \
                 WHERE memory = ?1 AND thing = ?2 AND by_cable = 1 AND retired_at IS NULL",
                (origin, thing, &self.agent.name),
            )?;
            if changed == 0 {
                continue;
            }
            let (name, drawer): (String, String) = self.conn.query_row(
                "SELECT name, drawer FROM thing WHERE id = ?1",
                [thing],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            let mut said = self.label(&name, &drawer);
            if *origin != memory {
                write!(said, " | #{origin}").ok();
            }
            retired.push(said);
        }
        Ok(retired)
    }
}
