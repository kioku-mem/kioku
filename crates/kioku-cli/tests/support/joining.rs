//! Helpers for the tests of `kioku admin thing merge` and `kioku admin thing move`: the owner's commands, the cables and the mentions
//! that `kioku wire` would write, written by hand with the rules of the database in force, and a dump of everything that a refusal
//! may not touch. They are methods of the house of `seeing.rs`.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, TestResult};
use crate::seeing::{Res, Seeing};
use std::fmt::Write as _;

/// The hour of the database, as the rules of the database want it written.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// A thing name joined to a drawer with an at sign, built here so that no file holds the text of an address.
pub fn at(name: &str, drawer: &str) -> String {
    format!("{name}@{drawer}")
}

/// Whether the text is plain ASCII with no control character but the line break.
fn plain_text(text: &str) -> bool {
    text.is_ascii() && !text.chars().any(|c| c.is_control() && c != '\n')
}

impl Seeing {
    /// Runs `kioku admin thing <args>` as `agent`, or as nobody when it is `None`, whatever it answers.
    pub fn admin_thing(&self, agent: Option<&str>, args: &[&str]) -> Res<Out> {
        let mut words = vec!["admin", "thing"];
        words.extend_from_slice(args);
        let run = self.sandbox.kioku(&words);
        let run = match agent {
            Some(name) => run.agent(name),
            None => run,
        };
        run.run()
    }

    /// Runs the command as the owner and checks that it was done: status 0, the answer on the normal output only and in plain text.
    pub fn done(&self, args: &[&str]) -> Res<Out> {
        let out = self.admin_thing(None, args)?;
        assert_eq!(out.code, 0, "{args:?}: {out:?}");
        assert!(out.stderr.is_empty(), "{args:?}: {out:?}");
        assert!(plain_text(&out.stdout), "{args:?}: {out:?}");
        Ok(out)
    }

    /// Runs the command as `agent` and checks that it was refused with `code`: the cause on the error output after `kioku: `,
    /// nothing on the normal output, nothing written and nothing but plain text.
    pub fn refused_as(&self, agent: Option<&str>, args: &[&str], code: i32) -> Res<Out> {
        let before = self.dump()?;
        let out = self.admin_thing(agent, args)?;
        assert_eq!(out.code, code, "{agent:?}: {args:?}: {out:?}");
        assert!(out.stderr.starts_with("kioku: "), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        assert!(plain_text(&out.stderr), "{args:?}: {out:?}");
        assert_eq!(self.dump()?, before, "{args:?} left something written");
        Ok(out)
    }

    /// `refused_as` for the owner.
    pub fn refused(&self, args: &[&str], code: i32) -> Res<Out> {
        self.refused_as(None, args, code)
    }

    /// Checks that the command is refused with `code` and that its cause holds the piece.
    pub fn refused_with(&self, args: &[&str], code: i32, piece: &str) -> Res<Out> {
        let out = self.refused(args, code)?;
        assert!(
            out.stderr.contains(piece),
            "{args:?} lacks {piece}: {out:?}"
        );
        Ok(out)
    }

    /// Every row of the map, of the memories, of the events, of the tasks and of the jots, and the counters, as text.
    pub fn dump(&self) -> Res<String> {
        let mut text = String::new();
        for (table, order) in [
            ("thing", "id"),
            ("thing_alias", "id"),
            ("mention", "memory, thing"),
            ("cable", "id"),
            ("thing_move", "id"),
            ("memory", "id"),
            ("event", "1"),
            ("task", "1"),
            ("jot", "1"),
            ("sqlite_sequence", "name"),
        ] {
            text.push_str(&self.rows(table, order, "1")?);
        }
        Ok(text)
    }

    /// The rows of one table that pass a condition, each as one line with all its columns, in the order asked.
    pub fn rows(&self, table: &str, order: &str, condition: &str) -> Res<String> {
        let conn = self.sandbox.raw()?;
        let mut text = String::new();
        let mut statement = conn.prepare(&format!(
            "SELECT * FROM {table} WHERE {condition} ORDER BY {order}"
        ))?;
        let columns = statement.column_count();
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            for column in 0..columns {
                let value: rusqlite::types::Value = row.get(column)?;
                write!(text, "{value:?}|")?;
            }
            text.push('\n');
        }
        Ok(text)
    }

    /// What lives outside the map and that no merge or move touches: the rows and the states of the memories, the events, the tasks.
    pub fn outside(&self) -> Res<String> {
        self.cell(
            "SELECT (SELECT count(*) FROM memory) || '|' || (SELECT count(*) FROM event) || '|' || (SELECT count(*) FROM task) \
             || '|' || (SELECT count(*) FROM jot) || '|' || (SELECT count(*) FROM link) || '|' || (SELECT count(*) FROM supersession) \
             || '|' || (SELECT ifnull(group_concat(id || drawer || state, ','), '') FROM (SELECT id, drawer, state FROM memory ORDER BY id))",
        )
    }

    /// Gives a drawer an alias.
    pub fn drawer_alias(&self, drawer: &str, alias: &str) -> TestResult {
        let out = self
            .sandbox
            .kioku(&["admin", "drawer", "alias", drawer, alias])
            .run()?;
        assert_eq!(out.code, 0, "{out:?}");
        Ok(())
    }

    /// Writes by hand the cable of a paper (the owner says it) between two things, and gives its id.
    pub fn paper_cable(&self, ends: (&str, &str, &str, &str), paper: &str) -> Res<String> {
        let (from, kind, to, state) = ends;
        self.sql(&format!(
            "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) \
             VALUES ({from}, '{kind}', {to}, '{state}', '{paper}', 'The paper says so', '2026-06-10', 'pat')"
        ))?;
        self.cell("SELECT max(id) FROM cable")
    }

    /// Writes by hand the cable that `agent` says from a memory, with the start of the body of the memory as its phrase, and gives its id.
    pub fn memory_cable(
        &self,
        ends: (&str, &str, &str, &str),
        memory: i64,
        agent: &str,
    ) -> Res<String> {
        let (from, kind, to, state) = ends;
        self.sql(&format!(
            "INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) VALUES ({from}, '{kind}', {to}, '{state}', {memory}, \
             (SELECT substr(body, 1, 12) FROM memory WHERE id = {memory}), (SELECT substr(created_at, 1, 10) FROM memory WHERE id = {memory}), '{agent}')"
        ))?;
        self.cell("SELECT max(id) FROM cable")
    }

    /// Retires a cable by hand, in the name of `who`.
    pub fn retire_cable(&self, id: &str, who: &str) -> TestResult {
        self.sql(&format!(
            "UPDATE cable SET retired_at = {NOW}, retired_by = '{who}' WHERE id = {id}"
        ))
    }

    /// Says by hand that a memory talks about a thing, in the name of `agent`; `by_cable` is 1 for a mention that only a cable holds.
    pub fn mention_row(&self, memory: i64, thing: &str, agent: &str, by_cable: i32) -> TestResult {
        self.sql(&format!(
            "INSERT INTO mention (memory, thing, agent, by_cable) VALUES ({memory}, {thing}, '{agent}', {by_cable})"
        ))
    }

    /// Retires a mention that a cable holds, by hand.
    pub fn retire_mention(&self, memory: i64, thing: &str) -> TestResult {
        self.sql(&format!(
            "UPDATE mention SET retired_at = {NOW}, retired_by = 'pat' WHERE memory = {memory} AND thing = {thing}"
        ))
    }

    /// The ends and the retirement of one cable: `from>to:live or retired:who retired it`.
    pub fn cable_ends(&self, id: &str) -> Res<String> {
        self.cell(&format!(
            "SELECT from_thing || '>' || to_thing || ':' || (retired_at IS NULL) || ':' || ifnull(retired_by, '-') FROM cable WHERE id = {id}"
        ))
    }

    /// What no merge changes of a cable: all of it but its ends and its retirement.
    pub fn cables_kept(&self) -> Res<String> {
        self.cell(
            "SELECT ifnull(group_concat(id || '|' || kind || '|' || state || '|' || ifnull(memory, '-') || '|' || ifnull(paper, '-') \
             || '|' || phrase || '|' || ifnull(phrase2, '-') || '|' || said_on || '|' || agent || '|' || confirmed || '|' || at \
             || '|' || ifnull(retired_from, '-') || '|' || ifnull(retired_phrase, '-'), ';'), '') FROM (SELECT * FROM cable ORDER BY id)",
        )
    }

    /// The mentions of a memory, each as `thing/by_cable/live`, by thing.
    pub fn mentions_of(&self, memory: i64) -> Res<String> {
        self.cell(&format!(
            "SELECT ifnull(group_concat(thing || '/' || by_cable || '/' || (retired_at IS NULL), ' '), '') \
             FROM (SELECT * FROM mention WHERE memory = {memory} ORDER BY thing)"
        ))
    }

    /// Who said each mention and when, apart from which thing it is of: it never changes.
    pub fn mention_authors(&self) -> Res<String> {
        self.cell(
            "SELECT ifnull(group_concat(memory || ':' || agent || ':' || at, ' '), '') \
             FROM (SELECT * FROM mention ORDER BY memory, agent, at)",
        )
    }

    /// The aliases of a thing, each as `plain:memory:who gave it`, by plain form.
    pub fn aliases_of(&self, thing: &str) -> Res<String> {
        self.cell(&format!(
            "SELECT ifnull(group_concat(plain || ':' || ifnull(memory, '-') || ':' || agent, ' '), '') \
             FROM (SELECT * FROM thing_alias WHERE thing = {thing} ORDER BY plain)"
        ))
    }

    /// The thing that a thing was merged into, `-` when it was not.
    pub fn merged_into(&self, thing: &str) -> Res<String> {
        self.cell(&format!(
            "SELECT ifnull(merged_into, '-') FROM thing WHERE id = {thing}"
        ))
    }

    /// The drawer that a thing lives in.
    pub fn drawer_of(&self, thing: &str) -> Res<String> {
        self.cell(&format!("SELECT drawer FROM thing WHERE id = {thing}"))
    }

    /// Checks that the hour of the database written in a column of a thing is of the last five minutes.
    pub fn recent(&self, sql_hour: &str) -> TestResult {
        let fresh = self.cell(&format!(
            "SELECT abs(strftime('%s', {sql_hour}) - strftime('%s', 'now')) < 300"
        ))?;
        assert_eq!(fresh, "1", "{sql_hour} is not recent");
        Ok(())
    }
}

/// The first line of what a command said.
pub fn first_line(out: &Out) -> String {
    out.stdout.lines().next().unwrap_or_default().to_owned()
}

/// The lines of the error output that list a way to name a thing: they start with two spaces and something that is not a space.
pub fn listed(out: &Out) -> Vec<String> {
    out.stderr
        .lines()
        .filter(|line| {
            line.strip_prefix("  ")
                .is_some_and(|rest| !rest.starts_with(' '))
        })
        .map(|line| line.trim_start().to_owned())
        .collect()
}
