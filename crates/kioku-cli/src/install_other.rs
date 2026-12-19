//! Another memory that is already set up in a file of the settings of a tool. It only reads: it finds the entries of
//! servers, the commands of hooks, the names of plugins and the entries of a folder of plugins that are not Kioku's and
//! that have a word of a short list, and says the name of the entry or the word. It never gives the command, its arguments
//! or its environment.

use crate::hookup_trust::plain;
use crate::install_file::Target;
use crate::install_shell::{is_kioku, parts, simple_commands, unwrap_kioku};
use serde_json::Value;
use std::path::Path;

/// The words that say that an entry or a hook belongs to another memory. This list is the only place of it.
/// Longer compound names (`basic-memory`, `supermemory`) precede `memory` so they match their own name.
const WORDS: [&str; 7] = [
    "engram",
    "claude-mem",
    "basic-memory",
    "supermemory",
    "mem0",
    "beads",
    "memory",
];
/// The name that Kioku gives to its own entry of server.
const OWN_SERVER: &str = "kioku";

/// Where in a file the entries of other tools are looked for.
pub(crate) enum Watch {
    /// Nowhere.
    Nothing,
    /// The commands of the hooks below the object at this place (an empty place is the whole file).
    Hooks(Vec<String>),
    /// The entries of the object of servers at this place.
    Servers(Vec<String>),
    /// The texts of the list at this place.
    Listed(Vec<String>),
}

/// The words of `WORDS` that name a specific other memory (all except plain `"memory"`, which matches ordinary prose).
pub(crate) fn specific_words() -> impl Iterator<Item = &'static str> {
    WORDS.iter().copied().filter(|word| *word != "memory")
}

/// The first word of the list that `text` has, in any case.
fn word_in(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    WORDS.iter().copied().find(|word| lower.contains(word))
}

/// The command of a server and its arguments, in one text. The command is a text or a list.
fn command_line(entry: &Value) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for key in ["command", "args"] {
        match entry.get(key) {
            Some(Value::String(text)) => parts.push(text),
            Some(Value::Array(list)) => parts.extend(list.iter().filter_map(Value::as_str)),
            _ => {}
        }
    }
    parts.join(" ")
}

/// The names of the servers, other than Kioku's, whose name or command line has a word of the list.
fn servers(top: &Value, place: &[String]) -> Vec<String> {
    let found = place.iter().try_fold(top, |value, name| value.get(name));
    found
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.as_str() != OWN_SERVER)
        .filter(|(name, entry)| word_in(name).is_some() || word_in(&command_line(entry)).is_some())
        .map(|(name, _)| plain(name))
        .collect()
}

/// Whether a hook command is the one that Kioku writes: one of its simple commands starts a program called `kioku`, in
/// quotes or not, that is told `hook`.
fn is_own(command: &Command<'_>) -> bool {
    command.simple().into_iter().flatten().any(|words| {
        parts(&words).is_some_and(|(_, program, after)| {
            let (program, after) = unwrap_kioku(program, after);
            is_kioku(program) && after.first().is_some_and(|word| word == "hook")
        })
    })
}

/// A hook command as a tool starts it: a line for a shell, or a program and its words (`command` and `args`), which the
/// tool starts without a shell.
pub(crate) enum Command<'a> {
    Line(&'a str),
    Words(&'a str, Vec<&'a str>),
}

impl Command<'_> {
    /// The simple commands that it starts, each as its words; a line that is not understood has none.
    pub(crate) fn simple(&self) -> Option<Vec<Vec<String>>> {
        match self {
            Command::Line(line) => simple_commands(line),
            Command::Words(program, words) => Some(vec![
                std::iter::once(program)
                    .chain(words)
                    .map(|word| (*word).to_owned())
                    .collect(),
            ]),
        }
    }

    /// The command in one text, its words joined by spaces.
    fn text(&self) -> String {
        match self {
            Command::Line(line) => (*line).to_owned(),
            Command::Words(program, words) => std::iter::once(program)
                .chain(words)
                .copied()
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}

/// Every hook command in `value`: the `command` of an object, with its `args` when it has a list of them.
pub(crate) fn commands<'a>(value: &'a Value, found: &mut Vec<Command<'a>>) {
    match value {
        Value::Object(map) => {
            for (name, inner) in map {
                match (name.as_str(), inner) {
                    ("command", Value::String(program)) => found.push(match map.get("args") {
                        Some(Value::Array(words)) => Command::Words(
                            program,
                            words.iter().filter_map(Value::as_str).collect(),
                        ),
                        _ => Command::Line(program),
                    }),
                    _ => commands(inner, found),
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|inner| commands(inner, found)),
        _ => {}
    }
}

/// The words of the list that the hook commands of the others have.
fn hooks(top: &Value, place: &[String]) -> Vec<String> {
    let Some(from) = place.iter().try_fold(top, |value, name| value.get(name)) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    commands(from, &mut all);
    all.iter()
        .filter(|command| !is_own(command))
        .map(Command::text)
        .filter_map(|command| word_in(&command))
        .map(str::to_owned)
        .collect()
}

/// The texts of the list at `place` that have a word of the list.
fn listed(top: &Value, place: &[String]) -> Vec<String> {
    let found = place.iter().try_fold(top, |value, name| value.get(name));
    found
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|text| word_in(text).is_some())
        .map(plain)
        .collect()
}

fn once(all: Vec<String>) -> Vec<String> {
    let mut once: Vec<String> = Vec::new();
    for name in all {
        if !once.contains(&name) {
            once.push(name);
        }
    }
    once
}

/// What names the other memories that the file at `path` has, looked for as `watch` says, each once, in the order they are
/// found. A file that is not there or is not JSON has none.
pub(crate) fn others_in(path: &Path, watch: &Watch) -> Vec<String> {
    let Some(top) = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return Vec::new();
    };
    once(match watch {
        Watch::Nothing => Vec::new(),
        Watch::Hooks(place) => hooks(&top, place),
        Watch::Servers(place) => servers(&top, place),
        Watch::Listed(place) => listed(&top, place),
    })
}

/// What names the other memories that the file of the target has. The verdict of the file says what is wrong with a file
/// that is not JSON.
pub(crate) fn others(target: &Target) -> Vec<String> {
    others_in(&target.path, &target.watch)
}

/// The names of the entries of the folder `dir` that have a word of the list, in the order of their names. Only the names
/// are read; a folder that is not there has none.
pub(crate) fn others_named(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| word_in(name).is_some())
        .map(|name| plain(&name))
        .collect();
    names.sort();
    names
}

/// Other memories in places of `platform` that the plan does not write directly (such as `.claude.json`,
/// `enabledPlugins` of Claude Code, and the plugins list and folder of `OpenCode`), matching `admin_detect::others`.
pub(crate) fn extra_for(
    platform: &str,
    user: &Path,
    claude_given: Option<&Path>,
    opencode_dir: &Path,
) -> Vec<String> {
    let mut found = Vec::new();
    match platform {
        "claude-code" => {
            let claude = claude_given.map_or_else(|| user.join(".claude"), Path::to_path_buf);
            let plugins = Watch::Servers(vec!["enabledPlugins".to_owned()]);
            found.extend(others_in(&claude.join("settings.json"), &plugins));
            let state = claude_given.unwrap_or(user).join(".claude.json");
            let servers = Watch::Servers(vec!["mcpServers".to_owned()]);
            found.extend(others_in(&state, &servers));
        }
        "opencode" => {
            let listed_v2 = Watch::Listed(vec!["plugins".to_owned()]);
            let listed_v1 = Watch::Listed(vec!["plugin".to_owned()]);
            for name in ["opencode.json", "opencode.jsonc"] {
                let file = opencode_dir.join(name);
                found.extend(others_in(&file, &listed_v2));
                found.extend(others_in(&file, &listed_v1));
            }
            found.extend(others_named(&opencode_dir.join("plugins")));
        }
        _ => {}
    }
    once(found)
}

/// The name of another memory without a `@marketplace` suffix when there is a name before `@`.
pub(crate) fn short_name(name: &str) -> &str {
    match name.split_once('@') {
        Some((head, _)) if !head.is_empty() => head,
        _ => name,
    }
}

/// Normalizes `note: another memory is set up in <path>: <name>` lines for `setup --list`: strips `@...` from each name
/// and keeps each memory name once. Other notes pass through untouched.
pub(crate) fn dedupe_notes(notes: Vec<String>) -> Vec<String> {
    const LEAD: &str = "note: another memory is set up in ";
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for note in notes {
        let Some((prefix, raw)) = note
            .strip_prefix(LEAD)
            .and_then(|rest| rest.rsplit_once(": "))
        else {
            out.push(note);
            continue;
        };
        let clean = short_name(raw);
        if seen.iter().any(|held| held.eq_ignore_ascii_case(clean)) {
            continue;
        }
        seen.push(clean.to_owned());
        out.push(format!("{LEAD}{prefix}: {clean}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::word_in;

    #[test]
    fn word_in_matches_all_supported_memory_names_without_shadowing() {
        assert_eq!(word_in("engram-mcp"), Some("engram"));
        assert_eq!(word_in("claude-mem@market.test"), Some("claude-mem"));
        assert_eq!(word_in("basic-memory"), Some("basic-memory"));
        assert_eq!(word_in("supermemory-mcp"), Some("supermemory"));
        assert_eq!(word_in("mem0"), Some("mem0"));
        assert_eq!(word_in("beads"), Some("beads"));
        assert_eq!(
            word_in("@modelcontextprotocol/server-memory"),
            Some("memory")
        );
        assert_eq!(word_in("formatter"), None);
    }
}
