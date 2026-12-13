//! The same command run by the terminal program and by the server, each on its own copy of one house.
#![allow(
    dead_code,
    reason = "each test file uses its own part of the support code"
)]

use super::house::{Out, Sandbox};
use super::speak::{GENERIC, Launch, Reply, Server};
use rusqlite::{Connection, types::ValueRef};
use serde_json::{Value, json};
use std::error::Error;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// Everything the database says, table by table, without the columns that change from one house to its copy.
pub fn dump(house: &Path) -> Result<String, Box<dyn Error>> {
    let connection = Connection::open(house.join(".kioku").join("kioku.db"))?;
    let mut tables = connection.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE '%fts%' \
         AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let names: Vec<String> = tables
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut text = String::new();
    for name in names {
        writeln!(text, "== {name}")?;
        let mut info =
            connection.prepare(&format!("SELECT name FROM pragma_table_info('{name}')"))?;
        let columns: Vec<String> = info
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|column| {
                !matches!(column.as_str(), "uid" | "via" | "at") && !column.ends_with("_at")
            })
            .collect();
        if columns.is_empty() {
            continue;
        }
        let list = columns.join(", ");
        let order = if connection
            .prepare(&format!("SELECT rowid FROM {name} LIMIT 1"))
            .is_ok()
        {
            "rowid"
        } else {
            "1"
        };
        let mut rows =
            connection.prepare(&format!("SELECT {list} FROM {name} ORDER BY {order}"))?;
        let mut cursor = rows.query([])?;
        while let Some(row) = cursor.next()? {
            let mut cells = Vec::new();
            for index in 0..columns.len() {
                cells.push(match row.get_ref(index)? {
                    ValueRef::Null => "NULL".to_owned(),
                    ValueRef::Integer(value) => value.to_string(),
                    ValueRef::Real(value) => value.to_string(),
                    ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
                        String::from_utf8_lossy(bytes).into_owned()
                    }
                });
            }
            text.push_str(&cells.join("|"));
            text.push('\n');
        }
    }
    Ok(text)
}

/// The ids of the tasks of a house, in the order they were made.
fn task_ids(house: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let connection = Connection::open(house.join(".kioku").join("kioku.db"))?;
    let mut statement = connection.prepare("SELECT id FROM task ORDER BY rowid")?;
    Ok(statement
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?)
}

/// A text with what changes from a house to its copy taken out: the folder of the house, the ids of its tasks and
/// the dates.
pub fn normalize(text: &str, house: &Path) -> Result<String, Box<dyn Error>> {
    let mut text = text.replace(&house.display().to_string(), "HOUSE");
    for (index, id) in task_ids(house)?.iter().enumerate() {
        text = text.replace(id.as_str(), &format!("TASK{}", index.saturating_add(1)));
    }
    Ok(strip_dates(&text))
}

/// Replaces every `YYYY-MM-DD` by `DATE` and every time stamp by `TS`.
fn strip_dates(text: &str) -> String {
    let bytes: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0_usize;
    while let Some(letter) = bytes.get(at) {
        let date = bytes.get(at..at.saturating_add(10)).filter(|part| {
            part.iter().enumerate().all(|(index, ch)| match index {
                4 | 7 => *ch == '-',
                _ => ch.is_ascii_digit(),
            })
        });
        if date.is_some() {
            let mut end = at.saturating_add(10);
            if bytes.get(end) == Some(&'T') {
                while bytes
                    .get(end)
                    .is_some_and(|ch| ch.is_ascii_digit() || matches!(ch, 'T' | ':' | '.'))
                {
                    end = end.saturating_add(1);
                }
                if bytes.get(end) == Some(&'Z') {
                    end = end.saturating_add(1);
                }
                out.push_str("TS");
            } else {
                out.push_str("DATE");
            }
            at = end;
        } else {
            out.push(*letter);
            at = at.saturating_add(1);
        }
    }
    out
}

/// What the terminal and the server each said and left, for the same command.
pub struct Both {
    pub terminal: Out,
    pub server: Reply,
    pub terminal_house: PathBuf,
    pub server_house: PathBuf,
}

/// The session both get when a test gives none: the server makes one of its own only when nobody gives one, and the
/// terminal never does, so a comparison gives them the same.
pub const TWIN_SESSION: &str = "twin-session";

/// A call of a tool of the server: its name and its arguments.
pub struct Call {
    pub tool: String,
    pub arguments: Value,
}

impl Call {
    /// A call of the tool `tool`.
    pub fn tool(tool: &str, arguments: Value) -> Self {
        Self {
            tool: tool.to_owned(),
            arguments,
        }
    }

    /// A call of the generic tool with these words and, when given, this input.
    pub fn words(words: &[&str], input: Option<&str>) -> Self {
        let mut arguments = json!({ "words": words });
        if let (Some(text), Some(map)) = (input, arguments.as_object_mut()) {
            map.insert("input".to_owned(), Value::String(text.to_owned()));
        }
        Self::tool(GENERIC, arguments)
    }
}

/// Runs the command by the terminal on the house of the sandbox and by the generic tool of the server on a copy of it
/// that was made before, and checks that they said the same and left the same database. `dir` is a folder of the house.
pub fn run_both(
    sandbox: &Sandbox,
    agent: Option<&str>,
    dir: Option<&Path>,
    args: &[&str],
    input: Option<&str>,
    session: Option<&str>,
) -> Result<Both, Box<dyn Error>> {
    let call = Call::words(args, input);
    run_twin(sandbox, (agent, dir, session), (args, input), &call)
}

/// Runs the words by the terminal (with the text of its input) and the call by the server, as `run_both` does: the
/// caller, the folder and the session are the same for both.
pub fn run_twin(
    sandbox: &Sandbox,
    who: (Option<&str>, Option<&Path>, Option<&str>),
    terminal: (&[&str], Option<&str>),
    call: &Call,
) -> Result<Both, Box<dyn Error>> {
    let (agent, dir, session) = who;
    let (args, input) = terminal;
    let copy = sandbox.copy_house("house-copy")?;
    let house = sandbox.house();
    let mut run = sandbox.kioku(args).stdin(input.unwrap_or("").as_bytes());
    let mut launch: Launch = sandbox.launch().house(&copy);
    if let Some(agent) = agent {
        run = run.agent(agent);
        launch = launch.agent(agent);
    }
    let session = session.unwrap_or(TWIN_SESSION);
    run = run.session(session);
    launch = launch.session(session);
    if let Some(dir) = dir {
        run = run.dir(dir);
        let relative = dir.strip_prefix(&house)?;
        launch = launch.dir(&copy.join(relative));
    } else {
        launch = launch.dir(&copy);
    }
    let terminal = run.run()?;
    let mut server: Server = launch.start()?;
    server.handshake()?;
    let reply = server.call(2, &call.tool, &call.arguments)?;
    server.finish()?;
    let both = Both {
        terminal,
        server: reply,
        terminal_house: house,
        server_house: copy,
    };
    both.agree(args)?;
    Ok(both)
}

impl Both {
    /// Fails unless the two said the same text with the same status and left the same database.
    fn agree(&self, args: &[&str]) -> Result<(), Box<dyn Error>> {
        let status = i64::from(self.terminal.code);
        assert_eq!(self.server.status(), Some(status), "{args:?}: status");
        assert_eq!(self.server.is_error, Some(status != 0), "{args:?}: isError");
        let said = normalize(&self.terminal.all(), &self.terminal_house)?;
        let served = normalize(self.server.text(), &self.server_house)?;
        assert_eq!(served, said, "{args:?}: the text");
        let shape = if status == 0 { 1 } else { 2 };
        assert_eq!(
            self.server.blocks.len(),
            shape,
            "{args:?}: blocks {:?}",
            self.server.blocks
        );
        if status != 0 {
            assert_eq!(
                self.server.blocks.get(1),
                Some(&format!("exit status {status}"))
            );
        }
        let first = normalize(&dump(&self.terminal_house)?, &self.terminal_house)?;
        let second = normalize(&dump(&self.server_house)?, &self.server_house)?;
        assert_eq!(second, first, "{args:?}: the database");
        Ok(())
    }
}

/// Runs the command by the terminal and by the server on the same house, which cannot be copied (it does not answer),
/// and checks that they said the same text with the same status.
pub fn run_alike(
    sandbox: &Sandbox,
    agent: Option<&str>,
    house: Option<&Path>,
    args: &[&str],
) -> Result<Both, Box<dyn Error>> {
    let mut run = sandbox.kioku(args).dir(&sandbox.outside());
    let mut launch = sandbox.launch().dir(&sandbox.outside());
    match house {
        Some(path) => {
            run = run.house(path);
            launch = launch.house(path);
        }
        None => launch = launch.no_house(),
    }
    if let Some(agent) = agent {
        run = run.agent(agent);
        launch = launch.agent(agent);
    }
    let terminal = run.no_house_if(house.is_none()).run()?;
    let mut server = launch.start()?;
    server.handshake()?;
    let reply = server.run(2, args, None)?;
    server.finish()?;
    assert_eq!(
        reply.status(),
        Some(i64::from(terminal.code)),
        "{args:?}: status"
    );
    assert_eq!(reply.text(), terminal.all(), "{args:?}: text");
    assert_eq!(reply.is_error, Some(terminal.code != 0));
    Ok(Both {
        terminal,
        server: reply,
        terminal_house: sandbox.house(),
        server_house: sandbox.house(),
    })
}
