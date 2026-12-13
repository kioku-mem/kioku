//! Helpers for the tests of the cables: memories with a text of their own, the cables and the mentions as the database holds them,
//! and a refusal check that also looks at the cables and the mentions.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::Out;
use crate::wiring::{Map, number_of};
use std::error::Error;

impl Map {
    /// Saves a memory with this title and text as `agent` in `drawer` and gives its number.
    pub fn say(
        &self,
        agent: &str,
        drawer: &str,
        title: &str,
        body: &str,
    ) -> Result<i64, Box<dyn Error>> {
        let out = self
            .sandbox
            .kioku(&[
                "save", "--drawer", drawer, "--kind", "lesson", "--", title, body,
            ])
            .agent(agent)
            .past_the_door()?;
        assert_eq!(out.code, 0, "{out:?}");
        number_of(&out)
    }

    /// Runs `kioku wire <memory>` with one `--cable` for each text and checks that it was done.
    pub fn cabled(&self, agent: &str, memory: i64, cables: &[&str]) -> Result<Out, Box<dyn Error>> {
        let args = options("--cable", cables);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.wired(agent, memory, &args)
    }

    /// Runs `kioku wire <memory>` with the arguments and checks that it was refused with `code` and that it left nothing written:
    /// not a thing, an alias, a cable or a mention.
    pub fn rejected(
        &self,
        agent: &str,
        memory: i64,
        args: &[&str],
        code: i32,
    ) -> Result<Out, Box<dyn Error>> {
        let before = self.everything()?;
        let out = self.refused(agent, memory, args, code)?;
        assert_eq!(
            self.everything()?,
            before,
            "{args:?} left something written"
        );
        Ok(out)
    }

    /// Runs one `--cable` that has to be refused with `code`.
    pub fn bad_cable(
        &self,
        agent: &str,
        memory: i64,
        cable: &str,
        code: i32,
    ) -> Result<Out, Box<dyn Error>> {
        self.rejected(agent, memory, &["--cable", cable], code)
    }

    /// Runs one `--retire` that has to be refused with `code`.
    pub fn bad_retire(
        &self,
        agent: &str,
        memory: i64,
        union: &str,
        code: i32,
    ) -> Result<Out, Box<dyn Error>> {
        self.rejected(agent, memory, &["--retire", union], code)
    }

    /// The things, aliases, cables and mentions as the database holds them, with who retired what.
    pub fn everything(&self) -> Result<String, Box<dyn Error>> {
        let rest = self.text(
            "SELECT (SELECT ifnull(group_concat(id || ':' || kind || ':' || state || ':' || memory || ':' || agent || ':' \
             || ifnull(retired_at, '-') || ':' || ifnull(retired_by, '-'), ';'), '') FROM (SELECT * FROM cable ORDER BY id)) \
             || '/' || (SELECT ifnull(group_concat(memory || '-' || thing || '-' || agent || '-' || by_cable || '-' \
             || ifnull(retired_at, '-') || '-' || ifnull(retired_by, '-'), ';'), '') \
             FROM (SELECT * FROM mention ORDER BY memory, thing))",
        )?;
        Ok(format!("{}/{rest}", self.fingerprint()?))
    }

    /// The day of a memory, as a cable keeps it.
    pub fn day(&self, memory: i64) -> Result<String, Box<dyn Error>> {
        self.text(&format!(
            "SELECT substr(created_at, 1, 10) FROM memory WHERE id = {memory}"
        ))
    }

    /// How many cables of the memory are alive.
    pub fn live(&self, memory: i64) -> Result<String, Box<dyn Error>> {
        self.text(&format!(
            "SELECT count(*) FROM cable WHERE memory = {memory} AND retired_at IS NULL"
        ))
    }

    /// Writes things by hand, all with the same kind: `(drawer, name)` for each.
    pub fn hand_things(&self, kind: &str, things: &[(&str, &str)]) -> Result<(), Box<dyn Error>> {
        for (drawer, name) in things {
            self.hand_thing(drawer, name, kind, "bo")?;
        }
        Ok(())
    }

    /// Writes a cable by hand, from a memory and with the day of that memory.
    pub fn hand_cable(
        &self,
        (from, kind, to, state): (&str, &str, &str, &str),
        memory: i64,
        agent: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.hand(&format!(
            "INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) VALUES ({from}, '{kind}', {to}, '{state}', {memory}, \
             (SELECT substr(body, 1, 12) FROM memory WHERE id = {memory}), (SELECT substr(created_at, 1, 10) FROM memory WHERE id = {memory}), '{agent}')"
        ))?;
        Ok(())
    }
}

/// An option repeated with each value: `--cable a --cable b`.
pub fn options(option: &str, values: &[&str]) -> Vec<String> {
    values
        .iter()
        .flat_map(|value| [option.to_owned(), (*value).to_owned()])
        .collect()
}

/// The lines of the answer that start with `prefix`.
pub fn lines(out: &Out, prefix: &str) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

/// Whether the answer has this line, whole.
pub fn has_whole_line(out: &Out, line: &str) -> bool {
    out.stdout.lines().any(|found| found == line)
}

/// The first line of the answer.
pub fn first_line(out: &Out) -> String {
    out.stdout.lines().next().unwrap_or("").to_owned()
}
