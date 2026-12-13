//! Helpers for the tests of the watch, which run the executable from outside: lines of a record that a conversation could
//! leave (messages of the owner, answers of the agent, orders of the terminal, queued messages, lines of the watch
//! itself), the file of phrases of the house, and the call of a moment that gives back the context it said.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::window::{self, Record, Res, Window};
use serde_json::{Value, json};

/// How every line of the watch begins; the reading of the record looks for it.
pub const START: &str = "Kioku watch:";

/// A line of the agent that answers.
pub fn say() -> Value {
    window::said(1_000)
}

/// A message of the owner of the house.
pub fn owner(text: &str) -> Value {
    window::person(text)
}

/// A line of the agent with a call of the terminal that runs `command`, under the id `id`.
pub fn order(id: &str, command: &str) -> Value {
    json!({"type": "assistant", "isSidechain": false, "message": {"role": "assistant", "content": [
        {"type": "tool_use", "id": id, "name": "Bash", "input": {"command": command}}
    ]}})
}

/// A line of a subagent with a call of the terminal.
pub fn side_order(id: &str, command: &str) -> Value {
    let mut line = order(id, command);
    if let Some(object) = line.as_object_mut() {
        object.insert("isSidechain".to_owned(), Value::Bool(true));
    }
    line
}

/// A line of the agent with a call of the tool of the plug-in of Kioku, with the words `args`.
pub fn plug_in(id: &str, args: &[&str]) -> Value {
    json!({"type": "assistant", "isSidechain": false, "message": {"role": "assistant", "content": [
        {"type": "tool_use", "id": id, "name": "mcp__house__kioku", "input": {"args": args}}
    ]}})
}

/// The result of the call `id` that ended with an error.
pub fn failed(id: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": id, "is_error": true, "content": "Exit code 1"}
    ]}})
}

/// The result of the call `id` that ended well.
pub fn done(id: &str) -> Value {
    window::result(id, "ok")
}

/// A message that the person sent while the agent worked, as the record keeps it: an attachment of the kind
/// `queued_command`, with `prompt` and with the fields of `extra` besides.
pub fn queued(prompt: &Value, extra: &Value) -> Value {
    let mut attachment = serde_json::Map::new();
    attachment.insert("type".to_owned(), json!("queued_command"));
    attachment.insert("prompt".to_owned(), prompt.clone());
    for (key, value) in extra.as_object().into_iter().flatten() {
        attachment.insert(key.clone(), value.clone());
    }
    json!({"type": "attachment", "attachment": attachment})
}

/// A queued message with a text and nothing else.
pub fn queued_text(text: &str) -> Value {
    queued(&json!(text), &json!({}))
}

/// A line that a hook left in the record: an attachment of the kind `hook_additional_context`.
pub fn hook_line(event: &str, content: &Value) -> Value {
    json!({"type": "attachment", "attachment": {
        "type": "hook_additional_context", "hookEvent": event, "content": content
    }})
}

/// The line that the watch itself leaves when it speaks, in the event `event`.
pub fn own_line(event: &str) -> Value {
    hook_line(
        event,
        &json!([format!(
            "{START} 3 messages of the person and no write of yours in Kioku since this session began (2000-01-01 00:00 UTC)."
        )]),
    )
}

/// Marks a line as one of a subagent.
pub fn sidechain(mut line: Value) -> Value {
    if let Some(object) = line.as_object_mut() {
        object.insert("isSidechain".to_owned(), Value::Bool(true));
    }
    line
}

/// `n` messages of the owner, each followed by an answer of the agent, with texts that no phrase of a test matches.
pub fn pairs(n: usize, prefix: &str) -> Vec<Value> {
    let mut lines = Vec::new();
    for at in 0..n {
        lines.push(owner(&format!("{prefix} {at}")));
        lines.push(say());
    }
    lines
}

/// The file of phrases of the house, written as it is.
pub fn phrases(win: &Window, text: &str) -> Res<()> {
    phrases_bytes(win, text.as_bytes())
}

/// The same with bytes, for a file that is not text.
pub fn phrases_bytes(win: &Window, bytes: &[u8]) -> Res<()> {
    let folder = win.sandbox.house().join(".kioku").join("watch");
    std::fs::create_dir_all(&folder)?;
    Ok(std::fs::write(folder.join("corrections"), bytes)?)
}

/// A record made of `lines`.
pub fn record_of(lines: &[Value]) -> Record {
    let mut record = Record::default();
    for line in lines {
        record = record.with(line);
    }
    record
}

/// What `moment` says in a new session when the record is `lines`; `None` when it says nothing.
pub fn context_of(win: &Window, moment: &str, lines: &[Value]) -> Res<Option<String>> {
    let path = win.record(&record_of(lines))?;
    let call = win.call(moment, &path);
    Ok(win.answer(&call)?.context)
}

/// What the moment of the person says; the moment after a batch of tools must never carry the line of the watch.
pub fn both_say(win: &Window, lines: &[Value]) -> Res<Option<String>> {
    let first = context_of(win, window::PROMPT, lines)?;
    let second = context_of(win, window::BATCH, lines)?;
    assert!(
        !second.is_some_and(|text| text.contains(START)),
        "the moment after a batch spoke"
    );
    Ok(first)
}

/// Whether the text is the line of the watch.
pub fn is_line(text: &str) -> bool {
    text.starts_with(START)
}
