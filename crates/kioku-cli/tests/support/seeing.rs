//! A house for the tests of `kioku thing`: the owner pat, ana (who may write in the personal drawer), bo, wil (a worker), tia (tied to
//! the drawer app) and the drawers app, yard and lab. Things, aliases and mentions that `kioku wire` cannot write are written by
//! hand, with the rules of the database in force.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox, TestResult};
use std::error::Error;
use std::path::PathBuf;

pub type Res<T> = Result<T, Box<dyn Error>>;

pub struct Seeing {
    pub sandbox: Sandbox,
    pub home: String,
}

impl Seeing {
    pub fn new() -> Res<Self> {
        let sandbox = Sandbox::new()?;
        sandbox.open_house("pat", &["bo", "wil:worker"])?;
        let ana = sandbox
            .kioku(&["admin", "agent", "add", "ana", "--personal"])
            .run()?;
        assert_eq!(ana.code, 0, "{ana:?}");
        for (id, path) in [
            ("app", "projects/app"),
            ("yard", "projects/yard"),
            ("lab", "projects/lab"),
        ] {
            sandbox.add_drawer(id, path)?;
        }
        let mut seeing = Self {
            home: String::new(),
            sandbox,
        };
        seeing.agent("tia", &["--drawer", "app"])?;
        seeing.home = seeing.cell("SELECT id FROM drawer WHERE class = 'home'")?;
        Ok(seeing)
    }

    /// The house of `new`, with the drawer yard given a long name and the alias yd.
    pub fn with_yard_alias() -> Res<Self> {
        let house = Self::new()?;
        let out = house
            .sandbox
            .kioku(&[
                "admin",
                "drawer",
                "name",
                "yard",
                "The Yard Place",
                "--alias",
                "yd",
            ])
            .run()?;
        assert_eq!(out.code, 0, "{out:?}");
        Ok(house)
    }

    /// Registers an agent with the given options.
    pub fn agent(&self, name: &str, options: &[&str]) -> TestResult {
        let mut words = vec!["admin", "agent", "add", name];
        words.extend_from_slice(options);
        let out = self.sandbox.kioku(&words).run()?;
        assert_eq!(out.code, 0, "{words:?}: {out:?}");
        Ok(())
    }

    /// The folder that a short name stands for: `house`, `outside`, or a drawer of a repository.
    pub fn folder(&self, name: &str) -> PathBuf {
        match name {
            "house" => self.sandbox.house(),
            "outside" => self.sandbox.outside(),
            drawer => self.sandbox.house().join("projects").join(drawer),
        }
    }

    /// Saves a memory as `agent` in `drawer` and gives its number.
    pub fn save(&self, agent: &str, drawer: &str, title: &str) -> Res<i64> {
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
        let first = out.stdout.lines().next().ok_or("no first line")?;
        let rest = first.strip_prefix("saved #").ok_or("not a saved line")?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        Ok(digits.parse()?)
    }

    /// Runs `kioku wire <memory> <args>` as `agent` and checks that it was done.
    pub fn wire(&self, agent: &str, memory: i64, args: &[&str]) -> TestResult {
        let number = memory.to_string();
        let mut words = vec!["wire", number.as_str()];
        words.extend_from_slice(args);
        let out = self.sandbox.kioku(&words).agent(agent).run()?;
        assert_eq!(out.code, 0, "{args:?}: {out:?}");
        Ok(())
    }

    /// Runs statements by hand, skipping the program.
    pub fn sql(&self, sql: &str) -> TestResult {
        self.sandbox.raw()?.execute_batch(sql)?;
        Ok(())
    }

    /// The text that one query gives, as the first value of its first row.
    pub fn cell(&self, sql: &str) -> Res<String> {
        Ok(self
            .sandbox
            .raw()?
            .query_row(&format!("SELECT CAST(({sql}) AS TEXT)"), [], |row| {
                row.get::<_, Option<String>>(0)
            })?
            .unwrap_or_default())
    }

    fn insert_thing(
        &self,
        place: (&str, &str, &str, &str),
        agent: &str,
        fixed: bool,
    ) -> Res<String> {
        let (drawer, name, plain, kind) = place;
        let kind_sql = if kind.is_empty() {
            "NULL".to_owned()
        } else {
            format!("'{kind}'")
        };
        let fixed_sql = i32::from(fixed);
        self.sql(&format!(
            "INSERT INTO thing (drawer, name, plain, kind, fixed, agent) VALUES ('{drawer}', '{name}', '{plain}', {kind_sql}, {fixed_sql}, '{agent}')"
        ))?;
        self.cell(&format!(
            "SELECT id FROM thing WHERE drawer = '{drawer}' AND plain = '{plain}' AND ifnull(kind, '') = '{kind}'"
        ))
    }

    /// Writes a thing by hand (`kind` empty for none) and gives its id. A quote in a name is written doubled.
    pub fn thing(
        &self,
        drawer: &str,
        name: &str,
        plain: &str,
        kind: &str,
        agent: &str,
    ) -> Res<String> {
        self.insert_thing((drawer, name, plain, kind), agent, false)
    }

    /// Writes a fixed thing by hand.
    pub fn fixed_thing(&self, drawer: &str, name: &str, plain: &str, kind: &str) -> Res<String> {
        self.insert_thing((drawer, name, plain, kind), "pat", true)
    }

    /// Who says something about a memory: ana, who may write in the personal drawer, for a personal memory; bo for the rest.
    fn speaker(&self, memory: i64) -> Res<&'static str> {
        let drawer = self.cell(&format!("SELECT drawer FROM memory WHERE id = {memory}"))?;
        Ok(if drawer == "personal" { "ana" } else { "bo" })
    }

    /// Gives a thing an alias by hand; `memory` is the memory that gave it, `None` for the owner without a memory.
    pub fn alias(&self, thing: &str, alias: &str, plain: &str, memory: Option<i64>) -> TestResult {
        let (memory, agent) = match memory {
            Some(number) => (number.to_string(), self.speaker(number)?),
            None => ("NULL".to_owned(), "pat"),
        };
        self.sql(&format!(
            "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES ({thing}, '{alias}', '{plain}', {memory}, '{agent}')"
        ))
    }

    /// Says by hand that a memory talks about a thing.
    pub fn mention(&self, memory: i64, thing: &str) -> TestResult {
        let agent = self.speaker(memory)?;
        self.sql(&format!(
            "INSERT INTO mention (memory, thing, agent) VALUES ({memory}, {thing}, '{agent}')"
        ))
    }

    /// A mention that entered by a cable, retired when `retired` is true.
    pub fn cable_mention(&self, memory: i64, thing: &str, retired: bool) -> TestResult {
        self.sql(&format!(
            "INSERT INTO mention (memory, thing, agent, by_cable) VALUES ({memory}, {thing}, 'bo', 1)"
        ))?;
        if retired {
            self.sql(&format!(
                "UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'bo' WHERE memory = {memory} AND thing = {thing}"
            ))?;
        }
        Ok(())
    }

    /// Marks a thing as merged into another, as the database leaves it.
    pub fn merge(&self, from: &str, into: &str) -> TestResult {
        self.sql(&format!(
            "UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = {into} WHERE id = {from}"
        ))
    }

    /// Everything that a read may not touch: the rows of the memories and of the map, the events and the counters.
    pub fn fingerprint(&self) -> Res<String> {
        self.cell(
            "SELECT (SELECT count(*) FROM memory) || '/' || (SELECT count(*) FROM event) || '/' \
             || (SELECT ifnull(group_concat(id || name || ifnull(kind, '') || drawer || ifnull(merged_into, ''), ';'), '') FROM thing) || '/' \
             || (SELECT ifnull(group_concat(id || alias || thing, ';'), '') FROM thing_alias) || '/' \
             || (SELECT ifnull(group_concat(memory || '-' || thing || ifnull(retired_at, ''), ';'), '') FROM mention) || '/' \
             || (SELECT count(*) FROM cable) || '/' || (SELECT count(*) FROM thing_move) || '/' \
             || (SELECT count(*) FROM agent) || '/' || (SELECT ifnull(group_concat(id || state, ';'), '') FROM memory) || '/' \
             || (SELECT ifnull(group_concat(name || seq, ';'), '') FROM sqlite_sequence) || '/' \
             || (SELECT ifnull(group_concat(key || '=' || value, ';'), '') FROM meta)",
        )
    }

    /// Runs `kioku thing <args>` as `agent` from a folder, whatever it answers.
    pub fn run(&self, agent: &str, folder: &str, args: &[&str]) -> Res<Out> {
        let mut words = vec!["thing"];
        words.extend_from_slice(args);
        let dir = self.folder(folder);
        let out = self.sandbox.kioku(&words).agent(agent).dir(&dir).run()?;
        Ok(out)
    }

    /// Runs `kioku thing` and checks that it was answered: status 0, nothing on the error output, nothing written and no
    /// control character on the screen.
    pub fn shows(&self, agent: &str, folder: &str, args: &[&str]) -> Res<Out> {
        let before = self.fingerprint()?;
        let out = self.run(agent, folder, args)?;
        assert_eq!(out.code, 0, "{agent} in {folder}: {args:?}: {out:?}");
        assert!(out.stderr.is_empty(), "{args:?}: {out:?}");
        assert_eq!(self.fingerprint()?, before, "{args:?} wrote something");
        assert!(
            !out.stdout.chars().any(|c| c.is_control() && c != '\n'),
            "{args:?}: a control character in {out:?}"
        );
        Ok(out)
    }

    /// Runs `kioku thing` and checks that it was refused with `code`: the cause on the error output, which starts with `kioku: `,
    /// nothing on the normal output, nothing written and no control character.
    pub fn refuses(&self, agent: &str, folder: &str, args: &[&str], code: i32) -> Res<Out> {
        let before = self.fingerprint()?;
        let out = self.run(agent, folder, args)?;
        assert_eq!(out.code, code, "{agent} in {folder}: {args:?}: {out:?}");
        assert!(out.stderr.starts_with("kioku: "), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        assert_eq!(self.fingerprint()?, before, "{args:?} wrote something");
        assert!(
            !out.stderr.chars().any(|c| c.is_control() && c != '\n'),
            "{args:?}: a control character in {out:?}"
        );
        Ok(out)
    }
}

/// The first line of what came out.
pub fn head(out: &Out) -> &str {
    out.stdout.lines().next().unwrap_or_default()
}

/// The numbers of the memory lines of an answer, in the order they come.
pub fn memory_numbers(out: &Out) -> Vec<i64> {
    out.stdout
        .lines()
        .filter_map(|line| line.strip_prefix("  #"))
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

/// The line of the answer for one memory, from the text after its number.
pub fn memory_line(out: &Out, number: i64) -> Option<&str> {
    let start = format!("  #{number} | ");
    out.stdout
        .lines()
        .find_map(|line| line.strip_prefix(start.as_str()))
}

/// Whether the text starts like a day, `yyyy-mm-dd`, and returns what follows it.
pub fn after_day(text: &str) -> Option<&str> {
    let (day, rest) = (text.get(..10)?, text.get(10..)?);
    let shaped = day.chars().enumerate().all(|(at, c)| match at {
        4 | 7 => c == '-',
        _ => c.is_ascii_digit(),
    });
    shaped.then_some(rest)
}

/// The lines of an answer that give a way to ask for a thing: they start with two spaces and `kioku thing `.
pub fn typed_lines(out: &Out) -> Vec<String> {
    out.stderr
        .lines()
        .filter_map(|line| line.strip_prefix("  kioku thing "))
        .map(str::to_owned)
        .collect()
}

/// Splits a line as a terminal does: words apart by blanks, single quotes keep what is inside, and a backslash outside quotes
/// keeps the next letter.
pub fn words_of(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quoted = false;
    let mut escaped = false;
    for c in line.chars() {
        if escaped {
            current.push(c);
            escaped = false;
        } else if quoted {
            if c == '\'' {
                quoted = false;
            } else {
                current.push(c);
            }
        } else if c == '\'' {
            quoted = true;
            started = true;
        } else if c == '\\' {
            escaped = true;
            started = true;
        } else if c.is_whitespace() {
            if started {
                words.push(std::mem::take(&mut current));
                started = false;
            }
        } else {
            current.push(c);
            started = true;
        }
    }
    if started {
        words.push(current);
    }
    words
}

impl Seeing {
    /// Types each way to ask that a refusal lists, as `agent` from `folder`, and checks that each one shows a thing. Gives the first
    /// line of each answer.
    pub fn ask_each(&self, agent: &str, folder: &str, refusal: &Out) -> Res<Vec<String>> {
        let mut heads = Vec::new();
        for line in typed_lines(refusal) {
            let words = words_of(&line);
            let args: Vec<&str> = words.iter().map(String::as_str).collect();
            let out = self.shows(agent, folder, &args)?;
            heads.push(head(&out).to_owned());
        }
        Ok(heads)
    }
}
