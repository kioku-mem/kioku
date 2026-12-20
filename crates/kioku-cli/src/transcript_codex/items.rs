//! The items of a record of Codex: the texts of a message and who wrote them, the output of a call and its status, the
//! files that a patch names and the line of a command.

use crate::bounce_keys::TAIL_OPEN;
use crate::terminal_reader;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// How the instructions of AGENTS.md begin when Codex hands them to the model as a message of the user.
const INSTRUCTIONS: &str = "# AGENTS.md instructions";
/// The tools that run a line of commands in the terminal.
const COMMANDS: [&str; 3] = ["exec_command", "shell_command", "shell"];
/// The lines of a patch that name a file that it writes.
const PATCH_FILES: [&str; 4] = [
    "*** Add File: ",
    "*** Update File: ",
    "*** Delete File: ",
    "*** Move to: ",
];
/// How the output of a command or of a patch says its status.
const EXITS: [&str; 2] = ["Process exited with code ", "Exit code: "];
/// How the output of a call that a hook of the platform stopped begins.
const BLOCKED: &str = "Command blocked by ";

/// The role of a message.
pub(super) fn role(payload: &Map<String, Value>) -> Option<&str> {
    payload.get("role").and_then(Value::as_str)
}

/// The texts of the blocks of a message, each with the kind of source that Codex marks it with, when it marks one.
pub(super) fn blocks(payload: &Map<String, Value>) -> Vec<(&str, Option<&str>)> {
    if payload.get("type").and_then(Value::as_str) != Some("message") {
        return Vec::new();
    }
    let marks = payload
        .get("internal_chat_message_metadata_passthrough")
        .and_then(|meta| meta.get("content_item_metadata"))
        .and_then(Value::as_array);
    let content = payload.get("content").and_then(Value::as_array);
    content
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(at, block)| {
            let text = block.get("text").and_then(Value::as_str)?;
            let source = marks
                .and_then(|list| list.get(at))
                .and_then(|mark| mark.pointer("/provenance/type"))
                .and_then(Value::as_str);
            Some((text, source))
        })
        .collect()
}

/// The texts that the person wrote in a message of the user. A block that Codex marks with a source that is not the user
/// (the harness, a hook, a skill) is not the person's; with no mark, a block that begins with `<` (a context of the
/// harness, an image, a turn that was cut) or with the instructions of AGENTS.md is not either. A notice of a close of the
/// turn is never the person's.
pub(crate) fn person_texts(payload: &Map<String, Value>) -> Vec<&str> {
    if role(payload) != Some("user") {
        return Vec::new();
    }
    blocks(payload)
        .into_iter()
        .filter(|(text, source)| {
            let start = text.trim_start();
            let from_the_person = match source {
                Some(kind) => *kind == "user",
                None => !start.starts_with('<') && !start.starts_with(INSTRUCTIONS),
            };
            from_the_person && !start.is_empty() && !text.contains(TAIL_OPEN)
        })
        .map(|(text, _)| text)
        .collect()
}

/// The texts of a message that is not of the agent and carries the tail of a notice of a close of the turn.
pub(super) fn notices(payload: &Map<String, Value>) -> Vec<&str> {
    if role(payload) == Some("assistant") {
        return Vec::new();
    }
    blocks(payload)
        .into_iter()
        .map(|(text, _)| text)
        .filter(|text| text.contains(TAIL_OPEN))
        .collect()
}

/// The text of the output of a call: a text, or the texts of its blocks.
pub(super) fn output_text(output: Option<&Value>) -> String {
    match output {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// Whether an output says that its call failed: a hook of the platform stopped it, or the first status it says is not 0.
pub(super) fn failed(output: &str) -> bool {
    if output.starts_with(BLOCKED) {
        return true;
    }
    let first = EXITS
        .iter()
        .filter_map(|marker| output.find(marker).map(|at| (at, marker.len())))
        .min();
    let Some(rest) = first.and_then(|(at, len)| output.get(at.saturating_add(len)..)) else {
        return false;
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u64>().is_ok_and(|code| code != 0)
}

/// The files that a patch names, each made absolute from `dir` when it is relative.
pub(super) fn patched(text: &str, dir: Option<&Path>) -> Vec<PathBuf> {
    text.lines()
        .filter_map(|line| PATCH_FILES.iter().find_map(|head| line.strip_prefix(head)))
        .filter_map(|named| {
            let path = Path::new(named.trim());
            if path.is_absolute() {
                Some(path.to_path_buf())
            } else {
                dir.map(|dir| dir.join(path))
            }
        })
        .map(|path| terminal_reader::clean(&path))
        .collect()
}

/// The line of commands of a call of a tool of the terminal: `cmd`, or `command` as a text, or the script of a list that
/// starts a shell with `-c` or `-lc`, or the words of the list joined.
pub(super) fn command_of(name: &str, args: &Value) -> Option<String> {
    if !COMMANDS.contains(&name) {
        return None;
    }
    match args.get("cmd").or_else(|| args.get("command"))? {
        Value::String(text) => Some(text.clone()),
        Value::Array(words) => {
            let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
            match words.as_slice() {
                [_, flag, script] if matches!(*flag, "-c" | "-lc") => Some((*script).to_owned()),
                _ => Some(words.join(" ")),
            }
        }
        _ => None,
    }
}
