//! Helpers for the tests of the warning of a full window, which run the executable from outside: a house with its
//! agents, the settings of the platform in folders of the test, a record of the conversation made of lines, and the
//! two moments that can warn.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Run, Sandbox};
use serde_json::{Value, json};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub type Res<T> = Result<T, Box<dyn Error>>;

/// The moment that runs when the person writes.
pub const PROMPT: &str = "user-prompt-submit";
/// The moment that runs after a batch of tools.
pub const BATCH: &str = "post-tool-batch";
/// The moment that runs when a session starts after a compact.
pub const COMPACT: &str = "session-start-compact";

static NEXT: AtomicU32 = AtomicU32::new(0);

/// What a moment answered, taken apart.
pub struct Answer {
    pub value: Value,
    pub context: Option<String>,
    pub message: Option<String>,
}

impl Answer {
    pub fn warned(&self) -> bool {
        self.context.is_some()
    }
}

/// A house, the folders of the settings and the means to call the moments.
pub struct Window {
    pub sandbox: Sandbox,
    pub config: PathBuf,
    pub project: PathBuf,
    pub managed: PathBuf,
    pub agent: Option<String>,
    pub agent_raw: Option<std::ffi::OsString>,
}

/// One call of a moment, described before it runs.
pub struct Call<'a> {
    pub moment: &'a str,
    pub session: Option<String>,
    pub record: Option<PathBuf>,
    pub extra: Value,
    pub env: Vec<(String, String)>,
}

/// Lines of a record, one after the other.
#[derive(Default)]
pub struct Record(pub Vec<String>);

impl Record {
    pub fn with(mut self, line: &Value) -> Self {
        self.0.push(line.to_string());
        self
    }

    pub fn raw(mut self, text: &str) -> Self {
        self.0.push(text.to_owned());
        self
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut text = self.0.join("\n");
        text.push('\n');
        text.into_bytes()
    }
}

/// The usage that adds up to `used`: the four counts of the platform.
pub fn usage(used: u64) -> Value {
    json!({
        "input_tokens": 2,
        "cache_creation_input_tokens": 1000,
        "cache_read_input_tokens": used.saturating_sub(1102),
        "output_tokens": 100,
    })
}

/// A message of the assistant whose usage adds up to `used`, of the model `model`.
pub fn assistant(used: u64, model: &str) -> Value {
    json!({
        "type": "assistant",
        "isSidechain": false,
        "message": {
            "id": "msg_x", "model": model, "role": "assistant",
            "content": [{"type": "text", "text": "x"}],
            "usage": usage(used),
        },
    })
}

/// The same with the model of the tests.
pub fn said(used: u64) -> Value {
    assistant(used, MODEL)
}

/// The model that the records of the tests name.
pub const MODEL: &str = "claude-opus-5-5";

/// A message of the assistant of a subagent.
pub fn side(used: u64) -> Value {
    let mut line = said(used);
    if let Some(object) = line.as_object_mut() {
        object.insert("isSidechain".to_owned(), Value::Bool(true));
    }
    line
}

/// A message that the platform makes up itself.
pub fn synthetic() -> Value {
    assistant(0, "<synthetic>")
}

/// A line of the person with a short text.
pub fn hello() -> Value {
    json!({"type": "user", "message": {"role": "user", "content": "hola"}})
}

/// A line of the person with `text`.
pub fn person(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": text}})
}

/// The result of a tool call with `text`.
pub fn result(id: &str, text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": id, "content": text}
    ]}})
}

/// The cut that a compact leaves.
pub fn cut(trigger: &str, tokens: Value) -> Value {
    let mut meta = serde_json::Map::new();
    meta.insert("trigger".to_owned(), json!(trigger));
    meta.insert("preTokens".to_owned(), tokens);
    json!({"type": "system", "subtype": "compact_boundary", "content": "Conversation compacted",
        "compactMetadata": meta})
}

/// `n` letters.
pub fn letters(n: usize) -> String {
    "x".repeat(n)
}

/// The lowest used count that warns for a threshold: used times ten reaches threshold times nine.
pub fn lowest(threshold: u64) -> u64 {
    threshold.saturating_mul(9).div_ceil(10)
}

impl Window {
    /// A house with the agents `bo` and `wil` (a worker), and user settings with a window of 433000 (threshold 400000).
    pub fn new() -> Res<Self> {
        let sandbox = Sandbox::new()?;
        sandbox.open_house("pat", &["bo", "wil:worker"])?;
        let root = sandbox.root().to_path_buf();
        let window = Self {
            config: root.join("config"),
            project: root.join("project"),
            managed: root.join("managed.json"),
            sandbox,
            agent: Some("bo".to_owned()),
            agent_raw: None,
        };
        std::fs::create_dir_all(&window.config)?;
        std::fs::create_dir_all(window.project.join(".claude"))?;
        window.user(r#"{"autoCompactWindow": 433000}"#)?;
        Ok(window)
    }

    pub fn user(&self, text: &str) -> Res<()> {
        Ok(std::fs::write(self.config.join("settings.json"), text)?)
    }

    pub fn project_file(&self, text: &str) -> Res<()> {
        Ok(std::fs::write(
            self.project.join(".claude").join("settings.json"),
            text,
        )?)
    }

    pub fn local_file(&self, text: &str) -> Res<()> {
        Ok(std::fs::write(
            self.project.join(".claude").join("settings.local.json"),
            text,
        )?)
    }

    pub fn managed_file(&self, text: &str) -> Res<()> {
        Ok(std::fs::write(&self.managed, text)?)
    }

    /// A fresh session name.
    pub fn session() -> String {
        format!("s{}", NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Writes `record` in a new file and says its path.
    pub fn record(&self, record: &Record) -> Res<PathBuf> {
        let path = self.sandbox.root().join(format!(
            "record-{}.jsonl",
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, record.bytes())?;
        Ok(path)
    }

    /// The call of `moment` in a fresh session with `record`.
    #[allow(
        clippy::unused_self,
        reason = "the tests call it on the window they build, as they call the other methods"
    )]
    pub fn call<'a>(&self, moment: &'a str, record: &Path) -> Call<'a> {
        Call {
            moment,
            session: Some(Self::session()),
            record: Some(record.to_path_buf()),
            extra: json!({}),
            env: Vec::new(),
        }
    }

    /// The input that the platform would send for `call`.
    pub fn input(&self, call: &Call<'_>) -> Value {
        let mut base = serde_json::Map::new();
        base.insert(
            "cwd".to_owned(),
            json!(self.sandbox.house().display().to_string()),
        );
        if let Some(session) = &call.session {
            base.insert("session_id".to_owned(), json!(session));
        }
        if let Some(record) = &call.record {
            base.insert(
                "transcript_path".to_owned(),
                json!(record.display().to_string()),
            );
        }
        if let Some(extra) = call.extra.as_object() {
            for (key, value) in extra {
                base.insert(key.clone(), value.clone());
            }
        }
        Value::Object(base)
    }

    /// Runs `call` with `bytes` as its input and says what came out.
    pub fn run_bytes(&self, call: &Call<'_>, bytes: &[u8]) -> Res<Out> {
        self.run_tweaked(call, bytes, |run| run)
    }

    /// The same, with `tweak` changing how the program is started (the house it is given, the folder it runs in).
    pub fn run_tweaked(
        &self,
        call: &Call<'_>,
        bytes: &[u8],
        tweak: impl FnOnce(Run<'_>) -> Run<'_>,
    ) -> Res<Out> {
        let mut run = tweak(self.sandbox.kioku(&["hook", "claude-code", call.moment]))
            .env("CLAUDE_CONFIG_DIR", &self.config.display().to_string())
            .env("CLAUDE_PROJECT_DIR", &self.project.display().to_string())
            .env(
                "KIOKU_MANAGED_SETTINGS",
                &self.managed.display().to_string(),
            )
            .stdin(bytes);
        if let Some(raw) = &self.agent_raw {
            run = run.agent_os(raw.clone());
        } else if let Some(agent) = &self.agent {
            run = run.agent(agent);
        }
        for (name, value) in &call.env {
            run = run.env(name, value);
        }
        run.run()
    }

    pub fn run(&self, call: &Call<'_>) -> Res<Out> {
        self.run_bytes(call, self.input(call).to_string().as_bytes())
    }

    /// Calls the moment and takes the answer apart, checking its shape.
    pub fn answer(&self, call: &Call<'_>) -> Res<Answer> {
        let out = self.run(call)?;
        parse(&out, event_of(call.moment))
    }

    /// The path of the mark of a session.
    pub fn mark(&self, session: &str) -> PathBuf {
        self.sandbox
            .house()
            .join(".kioku")
            .join("session")
            .join(format!("{session}.warned"))
    }

    /// Whether `record` warns when the moment `moment` is called with `env` in a new session.
    pub fn warns(&self, moment: &str, record: &Record, env: &[(&str, &str)]) -> Res<bool> {
        let path = self.record(record)?;
        let mut call = self.call(moment, &path);
        call.env = env
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        Ok(self.answer(&call)?.warned())
    }

    /// The threshold of a test is where the line between not warning and warning is: with one used token less it does
    /// not warn and with the lowest that reaches ninety percent it does.
    pub fn threshold_is(&self, threshold: u64, env: &[(&str, &str)], model: &str) -> Res<()> {
        let at = lowest(threshold);
        let below = Record::default().with(&assistant(at.saturating_sub(1), model));
        let on = Record::default().with(&assistant(at, model));
        assert!(
            !self.warns(PROMPT, &below, env)?,
            "{threshold} with {env:?}: {} must not warn",
            at.saturating_sub(1)
        );
        assert!(
            self.warns(PROMPT, &on, env)?,
            "{threshold} with {env:?}: {at} must warn"
        );
        Ok(())
    }

    /// With no threshold nothing warns, however full the context.
    pub fn no_threshold(&self, env: &[(&str, &str)], model: &str) -> Res<()> {
        let record = Record::default().with(&assistant(5_000_000, model));
        assert!(!self.warns(PROMPT, &record, env)?, "{env:?} must not warn");
        Ok(())
    }
}

fn event_of(moment: &str) -> &'static str {
    match moment {
        PROMPT => "UserPromptSubmit",
        BATCH => "PostToolBatch",
        _ => "SessionStart",
    }
}

/// Checks the shape of an answer of a hook and takes it apart.
pub fn parse(out: &Out, event: &str) -> Res<Answer> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    assert_eq!(out.stdout.matches('\n').count(), 1, "{out:?}");
    let value: Value = serde_json::from_str(&out.stdout)?;
    let object = value.as_object().ok_or("the answer is not an object")?;
    for key in object.keys() {
        assert!(
            key == "hookSpecificOutput" || key == "systemMessage",
            "{out:?}"
        );
    }
    let context = match object.get("hookSpecificOutput") {
        None => None,
        Some(special) => {
            let special = special.as_object().ok_or("not an object")?;
            let mut names: Vec<&str> = special.keys().map(String::as_str).collect();
            names.sort_unstable();
            assert_eq!(names, ["additionalContext", "hookEventName"], "{out:?}");
            assert_eq!(special.get("hookEventName"), Some(&Value::from(event)));
            let text = special
                .get("additionalContext")
                .and_then(Value::as_str)
                .ok_or("no context")?;
            assert!(!text.is_empty(), "{out:?}");
            Some(text.to_owned())
        }
    };
    let message = object
        .get("systemMessage")
        .map(|text| text.as_str().map(str::to_owned).ok_or("no text"))
        .transpose()?;
    Ok(Answer {
        value,
        context,
        message,
    })
}
