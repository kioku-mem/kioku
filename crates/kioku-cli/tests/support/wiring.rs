//! A house for the tests of the commands that declare things: the owner pat, ana (who may write in the personal drawer), bo, wil
//! (a worker), tia (tied to the drawer app) and the drawers app and yard.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox, TestResult};
use std::error::Error;

/// A thing name joined to a drawer with an at sign, built here so that no file holds the text of an address.
pub fn at(name: &str, drawer: &str) -> String {
    format!("{name}@{drawer}")
}

pub struct Map {
    pub sandbox: Sandbox,
}

impl Map {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let sandbox = Sandbox::new()?;
        sandbox.open_house("pat", &["bo", "wil:worker"])?;
        let ana = sandbox
            .kioku(&["admin", "agent", "add", "ana", "--personal"])
            .run()?;
        assert_eq!(ana.code, 0, "{ana:?}");
        sandbox.add_drawer("app", "projects/app")?;
        sandbox.add_drawer("yard", "projects/yard")?;
        let tia = sandbox
            .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
            .run()?;
        assert_eq!(tia.code, 0, "{tia:?}");
        Ok(Self { sandbox })
    }

    /// Adds a drawer with the path under the house.
    pub fn add_drawer(&self, id: &str, path: &str) -> TestResult {
        self.sandbox.add_drawer(id, path)?;
        Ok(())
    }

    /// Saves a memory as `agent` in `drawer` and gives its number.
    pub fn save(&self, agent: &str, drawer: &str, title: &str) -> Result<i64, Box<dyn Error>> {
        let out = self
            .sandbox
            .kioku(&[
                "save",
                "--drawer",
                drawer,
                "--kind",
                "lesson",
                "--",
                title,
                "A body for the memory",
            ])
            .agent(agent)
            .past_the_door()?;
        assert_eq!(out.code, 0, "{out:?}");
        number_of(&out)
    }

    /// Runs `kioku wire <memory> <args>` as `agent`.
    pub fn wire(&self, agent: &str, memory: i64, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        let number = memory.to_string();
        let mut words = vec!["wire", number.as_str()];
        words.extend_from_slice(args);
        self.sandbox.kioku(&words).agent(agent).run()
    }

    /// Runs `kioku wire` and checks that it was done.
    pub fn wired(&self, agent: &str, memory: i64, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        let out = self.wire(agent, memory, args)?;
        assert_eq!(out.code, 0, "{args:?}: {out:?}");
        Ok(out)
    }

    /// Runs `kioku wire` and checks that it was refused with `code`, and that it left nothing written.
    pub fn refused(
        &self,
        agent: &str,
        memory: i64,
        args: &[&str],
        code: i32,
    ) -> Result<Out, Box<dyn Error>> {
        let before = self.fingerprint()?;
        let out = self.wire(agent, memory, args)?;
        assert_eq!(out.code, code, "{args:?}: {out:?}");
        assert_eq!(
            self.fingerprint()?,
            before,
            "{args:?} left something written"
        );
        let both = out.all();
        assert!(
            !both.chars().any(|c| c.is_control() && c != '\n'),
            "{args:?}: a control character in {both:?}"
        );
        Ok(out)
    }

    /// The text that one query gives, as the first value of its first row.
    pub fn text(&self, sql: &str) -> Result<String, Box<dyn Error>> {
        Ok(self
            .sandbox
            .raw()?
            .query_row(&format!("SELECT CAST(({sql}) AS TEXT)"), [], |row| {
                row.get::<_, Option<String>>(0)
            })?
            .unwrap_or_default())
    }

    /// Runs statements by hand, skipping the program.
    pub fn hand(&self, sql: &str) -> TestResult {
        self.sandbox.raw()?.execute_batch(sql)?;
        Ok(())
    }

    /// Everything that a refused command may not touch: the rows of the map and of the memories.
    pub fn fingerprint(&self) -> Result<String, Box<dyn Error>> {
        self.text(
            "SELECT (SELECT count(*) FROM memory) || '/' || (SELECT count(*) FROM event) || '/' \
             || (SELECT ifnull(group_concat(id || name || ifnull(kind, ''), ';'), '') FROM thing) || '/' \
             || (SELECT ifnull(group_concat(id || alias || thing, ';'), '') FROM thing_alias) || '/' \
             || (SELECT ifnull(group_concat(memory || '-' || thing, ';'), '') FROM mention) || '/' \
             || (SELECT ifnull(group_concat(name || seq, ';'), '') FROM sqlite_sequence)",
        )
    }

    /// The id of the live thing with this plain form and kind (`""` for none) in the drawer.
    pub fn thing(&self, drawer: &str, plain: &str, kind: &str) -> Result<String, Box<dyn Error>> {
        self.text(&format!(
            "SELECT id FROM thing WHERE drawer = '{drawer}' AND plain = '{plain}' AND ifnull(kind, '') = '{kind}'"
        ))
    }

    /// Who said that the memory talks about the thing, whether it came by a cable and when it was retired.
    pub fn mention(&self, memory: i64, thing: &str) -> Result<String, Box<dyn Error>> {
        self.text(&format!(
            "SELECT agent || '|' || by_cable || '|' || ifnull(retired_at, '-') FROM mention WHERE memory = {memory} AND thing = {thing}"
        ))
    }

    /// Writes a thing by hand, skipping the program.
    pub fn hand_thing(&self, drawer: &str, name: &str, kind: &str, agent: &str) -> TestResult {
        let plain = name.to_lowercase();
        let kind = if kind.is_empty() {
            "NULL".to_owned()
        } else {
            format!("'{kind}'")
        };
        self.hand(&format!(
            "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('{drawer}', '{name}', '{plain}', {kind}, '{agent}')"
        ))
    }
}

/// The number of the memory that a `saved #<n> | ...` line says.
pub fn number_of(out: &Out) -> Result<i64, Box<dyn Error>> {
    let first = out.stdout.lines().next().ok_or("no first line")?;
    let rest = first.strip_prefix("saved #").ok_or("not a saved line")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Ok(digits.parse()?)
}

/// Whether a line of the answer starts with `prefix` and holds every one of the pieces.
pub fn has_line(out: &Out, prefix: &str, pieces: &[&str]) -> bool {
    out.stdout
        .lines()
        .any(|line| line.starts_with(prefix) && pieces.iter().all(|piece| line.contains(piece)))
}
