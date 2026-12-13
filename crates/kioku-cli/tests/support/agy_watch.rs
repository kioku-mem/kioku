//! Helpers for the tests of the watch of Antigravity, which run the executable from outside: steps of a record that a chat
//! could leave (messages of the owner, answers of the model, commands, the line of the watch itself), the files of phrases
//! of the house and the call of `pre-invocation` with the number of the call inside the turn.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::agy::{CHAT, chat_input, hook, line};
use crate::harness::{Out, Sandbox};
use serde_json::{Value, json};
use std::error::Error;
use std::path::{Path, PathBuf};

pub type Res<T> = Result<T, Box<dyn Error>>;

/// How every line of the watch of Antigravity begins; the reading of the record looks for it.
pub const START: &str = "Kioku watch of this chat:";

/// A message of the owner of the house, as the platform keeps it: inside `USER_REQUEST`, with its metadata behind.
pub fn owner(text: &str) -> Value {
    json!({"type": "USER_INPUT", "source": "USER_EXPLICIT",
        "content": format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nthe time\n</ADDITIONAL_METADATA>")})
}

/// A step of the model that answers with a text.
pub fn say() -> Value {
    json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "content": "ok"})
}

/// A step of the model with a call of the tool `name` whose argument `CommandLine` is `command`.
pub fn call(name: &str, command: &str) -> Value {
    json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "tool_calls": [
        {"name": name, "args": {"CommandLine": command, "WaitMsBeforeAsync": 5000, "toolSummary": "x"}}
    ]})
}

/// A step of the model with a terminal command.
pub fn order(command: &str) -> Value {
    call("run_command", command)
}

/// The step that holds what a hook injected, with `text` inside, as the platform writes it.
pub fn injected(text: &str) -> Value {
    json!({"type": "SYSTEM_MESSAGE", "source": "SYSTEM_SDK", "content": format!(
        "The following is a <SYSTEM_MESSAGE> not actually sent by the user.\n\n<SYSTEM_MESSAGE>\nThe following system message was injected by a PreInvocation hook:\n{text}\n</SYSTEM_MESSAGE>")})
}

/// The line that the watch itself leaves when it speaks.
pub fn own_step() -> Value {
    injected(&format!(
        "{START} 3 messages of the person and no write of yours in Kioku since this chat began (2000-01-01 00:00 UTC)."
    ))
}

/// A message that counts for the watch and holds no phrase: long enough and not a question.
pub fn long(tag: &str) -> String {
    format!("Let me tell you more about the shop and the people there, a long story {tag}")
}

/// `n` messages that count, each with its answer.
pub fn pairs(n: usize, prefix: &str) -> Vec<Value> {
    let mut steps = Vec::new();
    for at in 0..n {
        steps.push(owner(&long(&format!("{prefix} {at}"))));
        steps.push(say());
    }
    steps
}

/// The files of phrases of the house.
pub fn phrases(sandbox: &Sandbox, corrections: &str, decisions: &str) -> Res<()> {
    let folder = sandbox.house().join(".kioku").join("watch");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(folder.join("corrections"), corrections)?;
    std::fs::write(folder.join("decisions"), decisions)?;
    Ok(())
}

/// A record with a step in each line, in the folder of the sandbox.
pub fn record(sandbox: &Sandbox, name: &str, steps: &[Value]) -> Res<PathBuf> {
    let path = sandbox.root().join(format!("agy-{name}.jsonl"));
    let lines: Vec<String> = steps
        .iter()
        .enumerate()
        .map(|(at, step)| {
            let mut step = step.clone();
            if let Some(object) = step.as_object_mut() {
                object.insert("step_index".to_owned(), json!(at));
            }
            step.to_string()
        })
        .collect();
    std::fs::write(&path, format!("{}\n", lines.join("\n")))?;
    Ok(path)
}

/// The number of the call inside the turn that the input carries.
pub enum Call {
    /// The field is not in the input.
    Absent,
    Null,
    Number(i64),
}

/// The input of `pre-invocation` with the record at `path` and the number of the call `which`.
pub fn input(dir: &Path, path: &Path, which: &Call) -> Res<String> {
    let mut value: Value = serde_json::from_str(&chat_input(
        "PreInvocation",
        dir,
        CHAT,
        &path.display().to_string(),
    ))?;
    let object = value.as_object_mut().ok_or("not an object")?;
    match which {
        Call::Absent => object.remove("invocationNum"),
        Call::Null => object.insert("invocationNum".to_owned(), Value::Null),
        Call::Number(n) => object.insert("invocationNum".to_owned(), json!(n)),
    };
    Ok(value.to_string())
}

/// Runs `pre-invocation` as `agent` in `dir` over the record made of `steps`, in the first call of the turn.
pub fn watch(sandbox: &Sandbox, dir: &Path, agent: Option<&str>, steps: &[Value]) -> Res<Out> {
    let path = record(sandbox, "one", steps)?;
    run(sandbox, dir, agent, &path, &Call::Number(0))
}

/// The same with the record already written and the number of the call given.
pub fn run(
    sandbox: &Sandbox,
    dir: &Path,
    agent: Option<&str>,
    path: &Path,
    which: &Call,
) -> Res<Out> {
    let text = input(dir, path, which)?;
    hook(sandbox, "pre-invocation", agent, dir, text.as_bytes())
}

/// What the answer says: the text of the injected step, or `None` when the answer is `{}`. Anything else is a failure.
pub fn said(out: &Out) -> Res<Option<String>> {
    let value = line(out)?;
    if value == json!({}) {
        return Ok(None);
    }
    let steps = value
        .get("injectSteps")
        .and_then(Value::as_array)
        .ok_or("no steps")?;
    assert_eq!(steps.len(), 1, "{out:?}");
    let text = value
        .pointer("/injectSteps/0/systemMessage/systemMessage")
        .and_then(Value::as_str)
        .ok_or("no text")?;
    Ok(Some(text.to_owned()))
}

/// Whether the text is a line of the watch.
pub fn is_line(text: &str) -> bool {
    text.starts_with(START)
}
