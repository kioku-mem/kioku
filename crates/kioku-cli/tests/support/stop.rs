//! Helpers for the tests of `kioku hook claude-code stop`, which run the executable from outside: a house with drawers
//! and agents, a record of a conversation written line by line, and the check of the answer.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Run, Sandbox, TestResult};
use serde_json::{Value, json};
use std::error::Error;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The words of the command that Claude Code starts when the agent closes a turn.
pub const STOP: [&str; 3] = ["hook", "claude-code", "stop"];

/// The most UTF-16 units that a notice may have.
pub const LIMIT: usize = 10_000;

/// The record of a conversation, as the platform leaves it: one line of JSON per event.
pub struct Rec {
    lines: Vec<String>,
    count: u32,
    cwd: PathBuf,
}

impl Rec {
    /// An empty record whose lines say `cwd` as their folder.
    pub fn new(cwd: &Path) -> Self {
        Self {
            lines: Vec::new(),
            count: 0,
            cwd: cwd.to_path_buf(),
        }
    }

    /// A line as it is.
    pub fn raw(&mut self, line: &Value) -> &mut Self {
        self.lines.push(line.to_string());
        self
    }

    /// A message of the person.
    pub fn person(&mut self, text: &str) -> &mut Self {
        self.raw(&self.person_line(text))
    }

    /// The line of a message of the person, to be changed before it is added.
    pub fn person_line(&self, text: &str) -> Value {
        json!({"type": "user", "isSidechain": false, "cwd": self.cwd.display().to_string(),
               "origin": {"kind": "human"}, "message": {"role": "user", "content": text}})
    }

    /// A call of a tool and its result, in the folder `cwd`; `fails` is the text of the error when the call failed.
    pub fn tool(
        &mut self,
        name: &str,
        input: &Value,
        cwd: &Path,
        fails: Option<&str>,
    ) -> &mut Self {
        self.count = self.count.saturating_add(1);
        let id = format!("toolu_{}", self.count);
        let folder = cwd.display().to_string();
        self.raw(&json!({"type": "assistant", "isSidechain": false, "cwd": folder,
            "message": {"role": "assistant", "content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}));
        let result = match fails {
            Some(text) => {
                json!({"type": "tool_result", "tool_use_id": id, "is_error": true, "content": text})
            }
            None => json!({"type": "tool_result", "tool_use_id": id, "content": "ok"}),
        };
        self.raw(&json!({"type": "user", "isSidechain": false, "cwd": folder,
            "message": {"role": "user", "content": [result]}}))
    }

    /// A `Write` of `path`, from the folder of the record.
    pub fn write(&mut self, path: &Path) -> &mut Self {
        let cwd = self.cwd.clone();
        self.tool(
            "Write",
            &json!({"file_path": path.display().to_string(), "content": "x"}),
            &cwd,
            None,
        )
    }

    /// A `Write` of a path as it is written, from the folder `cwd`.
    pub fn write_in(&mut self, path: &str, cwd: &Path) -> &mut Self {
        self.tool(
            "Write",
            &json!({"file_path": path, "content": "x"}),
            cwd,
            None,
        )
    }

    /// A `Write` that was denied.
    pub fn write_denied(&mut self, path: &Path) -> &mut Self {
        let cwd = self.cwd.clone();
        self.tool(
            "Write",
            &json!({"file_path": path.display().to_string(), "content": "x"}),
            &cwd,
            Some("PreToolUse hook error: the write was denied"),
        )
    }

    /// An `Edit` of `path`.
    pub fn edit(&mut self, path: &Path) -> &mut Self {
        let cwd = self.cwd.clone();
        self.tool(
            "Edit",
            &json!({"file_path": path.display().to_string(), "old_string": "a", "new_string": "b"}),
            &cwd,
            None,
        )
    }

    /// A `Bash` call in the folder of the record.
    pub fn bash(&mut self, command: &str) -> &mut Self {
        let cwd = self.cwd.clone();
        self.bash_in(command, &cwd)
    }

    /// A `Bash` call in the folder `cwd`.
    pub fn bash_in(&mut self, command: &str, cwd: &Path) -> &mut Self {
        self.tool(
            "Bash",
            &json!({"command": command, "description": "d"}),
            cwd,
            None,
        )
    }

    /// A `Bash` call that ended with an error.
    pub fn bash_fails(&mut self, command: &str) -> &mut Self {
        let cwd = self.cwd.clone();
        self.tool(
            "Bash",
            &json!({"command": command, "description": "d"}),
            &cwd,
            Some("Exit code 1"),
        )
    }

    /// A call of a tool of the plug-in of Kioku (the server may have any name) with the words of a Kioku order.
    pub fn plug_in(&mut self, server: &str, words: &[&str]) -> &mut Self {
        let cwd = self.cwd.clone();
        self.tool(
            &format!("mcp__{server}__kioku"),
            &json!({"args": words}),
            &cwd,
            None,
        )
    }

    /// A call of the plug-in that failed.
    pub fn plug_in_fails(&mut self, server: &str, words: &[&str]) -> &mut Self {
        let cwd = self.cwd.clone();
        self.tool(
            &format!("mcp__{server}__kioku"),
            &json!({"args": words}),
            &cwd,
            Some("kioku: there is no task"),
        )
    }

    /// What a close of the turn answered, as the platform leaves it in the record.
    pub fn notice(&mut self, text: &str) -> &mut Self {
        self.notice_of("Stop", text)
    }

    /// A notice of a hook of the moment `event`.
    pub fn notice_of(&mut self, event: &str, text: &str) -> &mut Self {
        self.raw(&json!({"type": "attachment", "isSidechain": false, "attachment": {"type": "hook_additional_context",
            "content": [text], "hookName": event, "hookEvent": event, "toolUseID": "hook_1"}}))
    }

    /// A compact of the conversation.
    pub fn compact(&mut self) -> &mut Self {
        self.raw(&json!({"type": "system", "subtype": "compact_boundary", "isSidechain": false, "content": "Conversation compacted"}))
    }

    /// The text of the record, with a line break after each line.
    pub fn text(&self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

/// A house with drawers `forge` (with one more folder), `quarry` and `app`, and agents `bo`, `wil` (a worker), `ted`
/// (tied to `forge`), `tia` (tied to `app`) and `hh` (tied to `home`), and the owner `pat`.
pub struct World {
    pub sb: Sandbox,
    pub forge: PathBuf,
    pub quarry: PathBuf,
    pub app: PathBuf,
    pub extra: PathBuf,
}

impl World {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let sb = Sandbox::new()?;
        sb.open_house("pat", &["bo", "wil:worker"])?;
        let forge = sb.add_drawer("forge", "projects/forge")?;
        let quarry = sb.add_drawer("quarry", "projects/quarry")?;
        let app = sb.add_drawer("app", "projects/app")?;
        let extra = sb.house().join("projects/extra");
        std::fs::create_dir_all(&extra)?;
        std::fs::create_dir_all(forge.join("src/deep"))?;
        for words in [
            &[
                "admin",
                "drawer",
                "folder",
                "add",
                "forge",
                "projects/extra",
            ][..],
            &["admin", "agent", "add", "ted", "--drawer", "forge"],
            &["admin", "agent", "add", "tia", "--drawer", "app"],
            &["admin", "agent", "add", "hh", "--drawer", "home"],
        ] {
            let done = sb.kioku(words).run()?;
            assert_eq!(done.code, 0, "{words:?}: {done:?}");
        }
        Ok(Self {
            sb,
            forge,
            quarry,
            app,
            extra,
        })
    }

    /// The folder of the house.
    pub fn house(&self) -> PathBuf {
        self.sb.house()
    }

    /// A folder outside the house.
    pub fn outside(&self) -> PathBuf {
        self.sb.outside()
    }

    /// An empty record that works in `forge`.
    pub fn rec(&self) -> Rec {
        Rec::new(&self.forge)
    }

    /// Where the record of the tests is kept.
    pub fn record_path(&self) -> PathBuf {
        self.sb.root().join("record.jsonl")
    }

    /// What Claude Code sends when the turn closes, with the record `record` and `cwd` as the folder.
    pub fn input(&self, record: &Path) -> Value {
        json!({"session_id": "abc123", "transcript_path": record.display().to_string(),
               "cwd": self.forge.display().to_string(), "permission_mode": "default",
               "hook_event_name": "Stop", "stop_hook_active": false, "last_assistant_message": "Done."})
    }

    /// Writes `rec` and closes the turn as `agent` (nobody when `None`), and gives the notice when the hook bounced.
    pub fn close(&self, agent: Option<&str>, rec: &Rec) -> Result<Option<String>, Box<dyn Error>> {
        self.close_with(agent, rec, |_| {})
    }

    /// The same, with a change to what Claude Code sends.
    pub fn close_with(
        &self,
        agent: Option<&str>,
        rec: &Rec,
        change: impl FnOnce(&mut Value),
    ) -> Result<Option<String>, Box<dyn Error>> {
        let path = self.record_path();
        std::fs::write(&path, rec.text())?;
        let mut input = self.input(&path);
        change(&mut input);
        self.close_input(agent, input.to_string().as_bytes())
    }

    /// Closes the turn with the bytes of the input as they are.
    pub fn close_input(
        &self,
        agent: Option<&str>,
        input: &[u8],
    ) -> Result<Option<String>, Box<dyn Error>> {
        let out = self.run(agent, input)?;
        answer(&out)
    }

    /// Runs the hook and gives what it did, whole.
    pub fn run(&self, agent: Option<&str>, input: &[u8]) -> Result<Out, Box<dyn Error>> {
        let run = self.sb.kioku(&STOP).dir(&self.house()).stdin(input);
        match agent {
            Some(name) => run.agent(name).run(),
            None => run.run(),
        }
    }

    /// The run of the hook in the house, to be changed before it starts.
    pub fn runner(&self) -> Run<'_> {
        self.sb.kioku(&STOP).dir(&self.house())
    }

    /// Writes `rec`, runs `run` with the good input for it and gives what the hook said.
    pub fn close_run(&self, run: Run<'_>, rec: &Rec) -> Result<Option<String>, Box<dyn Error>> {
        std::fs::write(self.record_path(), rec.text())?;
        let input = self.input(&self.record_path()).to_string();
        answer(&run.stdin(input.as_bytes()).run()?)
    }

    /// Whether a record bounces for `bo`.
    pub fn bounces(&self, rec: &Rec) -> Result<bool, Box<dyn Error>> {
        Ok(self.close(Some("bo"), rec)?.is_some())
    }

    /// A record in which the person asks and the agent writes `gate.rs` and `hinge.rs` in `forge`.
    pub fn two_in_forge(&self) -> Rec {
        let mut rec = self.rec();
        rec.person("build the gate")
            .write(&self.forge.join("gate.rs"))
            .write(&self.forge.join("hinge.rs"));
        rec
    }
}

/// How many UTF-16 units a text has.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Checks the answer of the hook: status 0, nothing on the errors, one line that is one object that is `{}` or has only
/// `hookSpecificOutput` with the event and the notice, and a notice that is one line with no control character and no
/// more than the limit. Gives the notice, or `None` for `{}`.
pub fn answer(out: &Out) -> Result<Option<String>, Box<dyn Error>> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    assert_eq!(out.stdout.matches('\n').count(), 1, "{out:?}");
    let value: Value = serde_json::from_str(&out.stdout)?;
    let object = value.as_object().ok_or("the answer is not an object")?;
    if object.is_empty() {
        return Ok(None);
    }
    assert_eq!(object.len(), 1, "{out:?}");
    let special = object
        .get("hookSpecificOutput")
        .and_then(Value::as_object)
        .ok_or("no hookSpecificOutput")?;
    let mut names: Vec<&str> = special.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["additionalContext", "hookEventName"], "{out:?}");
    assert_eq!(special.get("hookEventName"), Some(&Value::from("Stop")));
    let text = special
        .get("additionalContext")
        .and_then(Value::as_str)
        .ok_or("additionalContext is not a text")?
        .to_owned();
    assert!(!text.is_empty());
    for c in text.chars() {
        assert!(
            !c.is_control() && c != '\u{2028}' && c != '\u{2029}',
            "a control character in the notice: {c:?}"
        );
    }
    assert!(units(&text) <= LIMIT, "{} units", units(&text));
    Ok(Some(text))
}

/// The notice, which a test has asked to be there.
pub fn notice(found: Option<String>) -> Result<String, Box<dyn Error>> {
    found.ok_or_else(|| "the hook did not bounce and it had to".into())
}

/// Checks that a hook said nothing.
pub fn said_nothing(found: Option<String>, why: &str) -> TestResult {
    match found {
        None => Ok(()),
        Some(text) => Err(format!("it did not have to bounce ({why}) and said: {text}").into()),
    }
}

/// Everything in the database as text, to see that a run left it as it was.
pub fn dump(sb: &Sandbox) -> Result<String, Box<dyn Error>> {
    let conn = sb.raw()?;
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut out = String::new();
    for table in tables {
        let mut statement = conn.prepare(&format!("SELECT * FROM \"{table}\""))?;
        let columns = statement.column_count();
        let mut rows = statement.query([])?;
        writeln!(out, "-- {table}")?;
        while let Some(row) = rows.next()? {
            for index in 0..columns {
                write!(out, "{:?}|", row.get_ref(index)?)?;
            }
            out.push('\n');
        }
    }
    Ok(out)
}
