//! What `kioku setup` says, in plain words: the names of the tools and sentences, never a path or the name of a file.

use crate::install_house::DEFAULT_AGENT;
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
    if let Some(left) = tool.left {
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

/// What a run that set Kioku up says: what changed, or that nothing did.
pub(crate) fn set_up(tools: &[Tool]) -> String {
    let mut tools: Vec<&Tool> = tools.iter().collect();
    tools.sort_by_key(|tool| order(tool.name));
    let lines: String = tools.iter().map(|tool| line(tool)).collect();
    let wrote: Vec<&&Tool> = (tools.iter())
        .filter(|tool| tool.done != Done::Nothing)
        .collect();
    let connected = (tools.iter()).any(|tool| tool.left.is_none_or(|left| left.connected));
    if !connected {
        return format!(
            "Kioku could not connect any tool, so nothing changed.\n\n{lines}\nkioku setup --list shows each setting Kioku would change.\n"
        );
    }
    if wrote.is_empty() {
        return format!(
            "Kioku is already set up. Nothing changed.\n\n{lines}\nTo see what is set up: kioku setup --list\nTo undo all of it: kioku setup --undo\n"
        );
    }
    let mut text = format!("Kioku is set up.\n\n{lines}\n");
    for tool in wrote.iter().filter(|tool| !tool.others.is_empty()) {
        text.push_str(&beside(tool));
    }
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

/// What a run that found no tool says.
pub(crate) fn none() -> String {
    let names: Vec<&str> = TITLES.iter().map(|(_, title)| *title).collect();
    format!(
        "Kioku is ready, but it found no AI tool on this computer.\n\nYour memory is in its place, and no setting of any tool was changed.\nWhen you install a tool, run kioku setup again.\n\nKioku knows {}.\nIf you use another tool, kioku setup --other shows the lines to paste in its settings.\n",
        listed(&names)
    )
}
