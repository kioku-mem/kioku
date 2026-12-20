//! What `kioku setup` says, in plain words: the names of the tools and sentences, never a path or the name of a file, except
//! the folder of the program when the tools follow it there, a locked settings file, or a user instruction file that mentions another memory.

use crate::install_house::DEFAULT_AGENT;
use crate::install_instructions::{Mention, warnings};
use crate::install_write::Cause;
use crate::setup_skip::Left;
use std::fmt::Write;

/// The tools that Kioku knows, in the order the texts name them, each with the name that people know it by.
const TITLES: [(&str, &str); 11] = [
    ("claude-code", "Claude Code"),
    ("claude-desktop", "Claude Desktop"),
    ("codex", "Codex"),
    ("gemini-cli", "Gemini CLI"),
    ("antigravity", "Antigravity"),
    ("opencode", "OpenCode"),
    ("cursor", "Cursor"),
    ("vscode", "VS Code"),
    ("devin", "Devin"),
    ("kiro", "Kiro"),
    ("pi", "Pi"),
];

/// The tools whose own memory has no setting in a file, with where the person turns it off.
const BY_HAND: [(&str, &str); 3] = [
    (
        "claude-desktop",
        "Claude Desktop keeps its own memory in your Claude account. Kioku cannot turn it off from here; you can, in its settings.",
    ),
    (
        "vscode",
        "VS Code keeps its own memory in your GitHub account. Kioku cannot turn it off from here; you can, in the settings of that account.",
    ),
    (
        "devin",
        "Devin keeps its own memory on this computer. Kioku cannot turn it off from here; you can, in its settings.",
    ),
];

/// What a run that wrote the hooks of Codex says: Codex runs a new or changed hook only once the person trusts it.
const CODEX_TRUST: &str = "Codex runs the hooks of Kioku once you approve them with /hooks.\n";

/// What a run did in a tool.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Done {
    /// Nothing: the tool already had what Kioku puts.
    Nothing,
    /// It wrote in the tool.
    Wrote,
    /// It wrote in a tool that the earlier runs did not take.
    Added,
}

/// What the text says of one tool.
pub(crate) struct Tool {
    pub(crate) name: &'static str,
    pub(crate) done: Done,
    /// The hooks of the tool are written: it opens every session with the memory.
    pub(crate) alone: bool,
    /// The run turned off the own memory of the tool.
    pub(crate) off: bool,
    /// The names of the other memories that the settings of the tool have.
    pub(crate) others: Vec<String>,
    /// Another memory mentioned in the tool's user-wide instruction file, if any.
    pub(crate) instructions: Option<Mention>,
    /// The tool is left as it was, because its plan has a problem.
    pub(crate) left: Option<Left>,
}

/// The name that people know a tool by.
pub(crate) fn title(name: &str) -> &str {
    TITLES
        .iter()
        .find(|(known, _)| *known == name)
        .map_or(name, |(_, title)| title)
}

/// Where a tool goes in the texts.
pub(crate) fn order(name: &str) -> usize {
    TITLES
        .iter()
        .position(|(known, _)| *known == name)
        .unwrap_or(TITLES.len())
}

/// Names in a phrase: `a`, `a and b`, `a, b and c`.
fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The line of a tool: how it is connected, or why it was left.
fn line(tool: &Tool) -> String {
    if let Some(left) = &tool.left {
        return format!("{}: {}\n", title(tool.name), left.said);
    }
    let now = if tool.done == Done::Added { " now" } else { "" };
    let how = if tool.alone {
        "works on its own"
    } else {
        "works when the agent asks for it"
    };
    format!("{}: connected{now}. The memory {how}.\n", title(tool.name))
}

/// The sentence of a tool that already has other memories.
fn beside(tool: &Tool) -> String {
    let names: Vec<&str> = tool.others.iter().map(String::as_str).collect();
    let name = title(tool.name);
    if let [one] = names.as_slice() {
        format!(
            "{name} already has another memory, {one}. Kioku did not touch it, and the two will work side by side.\n"
        )
    } else {
        format!(
            "{name} already has other memories, {}. Kioku did not touch them, and they will work side by side with it.\n",
            listed(&names)
        )
    }
}

/// One plain-language import hint for another memory found in tool settings (no file paths or `@`).
fn import_hint_for(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("engram") {
        "To bring your Engram memories into Kioku: run engram export --all engram.json, then kioku import engram.json.\n".to_owned()
    } else if lower.contains("claude-mem") {
        "To bring your claude-mem memories into Kioku: export them to JSON with claude-mem's export script, then run kioku import <file.json>.\n".to_owned()
    } else if lower.contains("memory")
        && !lower.contains("basic-memory")
        && !lower.contains("supermemory")
    {
        "To bring your MCP Memory file into Kioku: run kioku import <memory.jsonl>.\n".to_owned()
    } else {
        format!(
            "To bring memories from {raw} into Kioku, see the import guide or run kioku import --help.\n"
        )
    }
}

/// Deduplicated import hints for all other memories across `tools`, in discovery order.
fn import_hints(tools: &[&&Tool]) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    for tool in tools {
        for other in &tool.others {
            let hint = import_hint_for(other);
            if !seen.contains(&hint) {
                out.push_str(&hint);
                seen.push(hint);
            }
        }
    }
    out
}

/// What a run that set Kioku up says: what changed, or that nothing did.
pub(crate) fn set_up(tools: &[Tool], moved: Option<&str>) -> String {
    let mut tools: Vec<&Tool> = tools.iter().collect();
    tools.sort_by_key(|tool| order(tool.name));
    let lines: String = tools.iter().map(|tool| line(tool)).collect();
    let instr = warnings(
        tools
            .iter()
            .filter(|t| t.left.is_none())
            .filter_map(|t| t.instructions.as_ref().map(|m| (title(t.name), m))),
    );
    let wrote: Vec<&&Tool> = (tools.iter())
        .filter(|tool| tool.done != Done::Nothing)
        .collect();
    let connected = (tools.iter()).any(|tool| tool.left.as_ref().is_none_or(|left| left.connected));
    if !connected {
        return format!(
            "Kioku could not connect any tool.\n\nYour memory is in its place, and no setting of any tool was changed.\n\n{lines}\nkioku setup --list shows each setting Kioku would change.\n"
        );
    }
    let head = match moved {
        Some(folder) => format!(
            "Kioku is set up. It is in another folder now, {folder}, and your tools start it from there."
        ),
        None if wrote.is_empty() => {
            return format!(
                "Kioku is already set up. Nothing changed.\n\n{lines}\n{instr}To see what is set up: kioku setup --list\nTo undo all of it: kioku setup --undo\n"
            );
        }
        None => "Kioku is set up.".to_owned(),
    };
    let mut text = format!("{head}\n\n{lines}\n");
    for tool in wrote.iter().filter(|tool| !tool.others.is_empty()) {
        text.push_str(&beside(tool));
    }
    text.push_str(&import_hints(&wrote));
    text.push_str(&instr);
    let off: Vec<&str> = (wrote.iter())
        .filter(|tool| tool.off)
        .map(|tool| title(tool.name))
        .collect();
    if !off.is_empty() {
        let itself = if off.len() == 1 {
            "itself"
        } else {
            "themselves"
        };
        writeln!(
            text,
            "The memory of {} {itself} is now off, so the two do not get mixed.",
            listed(&off)
        )
        .ok();
    }
    for (name, sentence) in BY_HAND {
        if wrote.iter().any(|tool| tool.name == name) {
            text.push_str(sentence);
            text.push('\n');
        }
    }
    if wrote.iter().any(|tool| tool.name == "codex" && tool.alone) {
        text.push_str(CODEX_TRUST);
    }
    text.push_str("A copy of every setting that changed is kept.\nTo see what changed: kioku setup --list\nTo undo all of it: kioku setup --undo\n\nRestart your tools and say hello.\n");
    text
}

/// The lines that connect a tool that Kioku does not know: the block of the server, with the whole path of `kioku-mcp`
/// because a desktop application does not have the folder of the program in its `PATH`, and the sentence for its
/// instructions. The path is the only one in the text.
pub(crate) fn other(mcp: &str) -> String {
    let command = serde_json::Value::String(mcp.to_owned());
    format!(
        "To connect a tool that Kioku does not know, paste these lines where your tool keeps its MCP servers:

{{
  \"mcpServers\": {{
    \"kioku\": {{
      \"command\": {command},
      \"args\": [],
      \"env\": {{ \"KIOKU_AGENT\": \"{DEFAULT_AGENT}\" }}
    }}
  }}
}}

Then add this sentence to the instructions your tool always reads:

You have a memory called Kioku. Its tools come from the server kioku: call memory_brief at the start of a session,
memory_search before you build something, and memory_save when something is decided or learned.
"
    )
}

/// What a run says when a write failed after the first one: the tool and the cause in words, and that everything is back as
/// it was. Only the settings that could not be put back are named by their path, with where their copies are, because the
/// person puts them back by hand.
pub(crate) fn unfinished(at: Option<(&str, Cause)>, stuck: &[String], copies: &str) -> String {
    let head = if stuck.is_empty() {
        "Kioku could not finish, so nothing was changed."
    } else {
        "Kioku could not finish, and some of what it changed could not be put back."
    };
    let mut text = format!("{head}\n\n");
    if let Some((name, cause)) = at {
        let because = match cause {
            Cause::ReadOnly => "they are read-only",
            Cause::Changed => "they changed while Kioku was writing",
            Cause::Full => "the disk is full",
            Cause::Other => "something on this computer stopped the write",
        };
        writeln!(
            text,
            "{}: its settings could not be written, because {because}.",
            title(name)
        )
        .ok();
    }
    if stuck.is_empty() {
        text.push_str("Everything Kioku had changed in this run is back as it was.\n");
    } else {
        writeln!(
            text,
            "These settings could not be put back as they were: {}\nWhat each one held before is kept in {copies}; one that is not there was made by Kioku and can be deleted.",
            stuck.join(", ")
        )
        .ok();
    }
    text.push_str("\nRun kioku setup again. If it stops again, kioku setup --list shows each setting Kioku would change.\n");
    text
}

/// What a run that found no tool says.
pub(crate) fn none() -> String {
    let names: Vec<&str> = TITLES.iter().map(|(_, title)| *title).collect();
    format!(
        "Kioku is ready, but it found no AI tool on this computer.\n\nYour memory is in its place, and no setting of any tool was changed.\nWhen you install a tool, run kioku setup again.\n\nKioku knows {}.\nIf you use another tool, kioku setup --other shows the lines to paste in its settings.\n",
        listed(&names)
    )
}

#[cfg(test)]
mod tests {
    use super::unfinished;
    use crate::install_write::Cause;

    // a setting that could not be put back is named by its path, with where its copy is, and the first line says so.
    #[test]
    fn a_setting_that_stays_changed_is_named_with_its_copy() {
        let stuck = ["/u/.codex/config.toml".to_owned()];
        let text = unfinished(
            Some(("codex", Cause::Full)),
            &stuck,
            "/u/.config/kioku/backups",
        );
        assert_eq!(
            text,
            "Kioku could not finish, and some of what it changed could not be put back.\n\nCodex: its settings could not be written, because the disk is full.\nThese settings could not be put back as they were: /u/.codex/config.toml\nWhat each one held before is kept in /u/.config/kioku/backups; one that is not there was made by Kioku and can be deleted.\n\nRun kioku setup again. If it stops again, kioku setup --list shows each setting Kioku would change.\n"
        );
        let ro = unfinished(
            Some(("cursor", Cause::ReadOnly)),
            &[],
            "/u/.config/kioku/backups",
        );
        assert!(
            ro.contains("Cursor: its settings could not be written, because they are read-only.\n"),
            "{ro}"
        );
    }

    #[test]
    fn set_up_prints_deduplicated_import_hints_without_paths() {
        use super::{Done, Tool, set_up};
        let tools = vec![
            Tool {
                name: "claude-code",
                done: Done::Wrote,
                alone: true,
                off: true,
                others: vec![
                    "engram".to_owned(),
                    "claude-mem".to_owned(),
                    "memory".to_owned(),
                    "beads".to_owned(),
                    "basic-memory".to_owned(),
                    "supermemory".to_owned(),
                ],
                instructions: None,
                left: None,
            },
            Tool {
                name: "opencode",
                done: Done::Wrote,
                alone: true,
                off: false,
                others: vec!["engram.js".to_owned()],
                instructions: None,
                left: None,
            },
        ];
        let text = set_up(&tools, None);
        let engram_hint = "To bring your Engram memories into Kioku: run engram export --all engram.json, then kioku import engram.json.";
        assert_eq!(text.matches(engram_hint).count(), 1, "{text}");
        assert!(
            text.contains("export them to JSON with claude-mem's export script"),
            "{text}"
        );
        assert!(
            text.contains(
                "To bring your MCP Memory file into Kioku: run kioku import <memory.jsonl>."
            ),
            "{text}"
        );
        assert!(
            text.contains("To bring memories from beads into Kioku"),
            "{text}"
        );
        assert!(
            text.contains("To bring memories from basic-memory into Kioku"),
            "{text}"
        );
        assert!(
            text.contains("To bring memories from supermemory into Kioku"),
            "{text}"
        );
        assert!(!text.contains('/') && !text.contains('@'), "{text}");
    }
}
