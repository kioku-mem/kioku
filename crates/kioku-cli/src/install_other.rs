//! Another memory that is already set up in a file the installer would change. It only reads: it finds the entries of
//! servers and the commands of hooks that are not Kioku's and that have a word of a short list, and says the name of the
//! entry or the word. It never gives the command, its arguments or its environment.

use crate::hookup_trust::plain;
use crate::install_file::Target;
use serde_json::Value;

/// The words that say that an entry or a hook belongs to another memory. This list is the only place of it.
const WORDS: [&str; 4] = ["engram", "memory", "mem0", "claude-mem"];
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

/// Whether a hook command is the one that Kioku writes: a program called `kioku` that is told `hook`.
fn is_own(command: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    words
        .iter()
        .zip(words.iter().skip(1))
        .any(|(program, next)| *next == "hook" && program.rsplit('/').next() == Some("kioku"))
}

/// Every text that is the `command` of an object in `value`.
pub(crate) fn commands<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::Object(map) => {
            for (name, inner) in map {
                match (name.as_str(), inner) {
                    ("command", Value::String(command)) => found.push(command),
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
    all.into_iter()
        .filter(|command| !is_own(command))
        .filter_map(word_in)
        .map(str::to_owned)
        .collect()
}

/// What names the other memories that the file of the target has, each once, in the order they are found. A file that is
/// not there or is not JSON has none: the verdict of the file says what is wrong with it.
pub(crate) fn others(target: &Target) -> Vec<String> {
    let Some(top) = std::fs::read(&target.path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return Vec::new();
    };
    let all = match &target.watch {
        Watch::Nothing => Vec::new(),
        Watch::Hooks(place) => hooks(&top, place),
        Watch::Servers(place) => servers(&top, place),
    };
    let mut once: Vec<String> = Vec::new();
    for name in all {
        if !once.contains(&name) {
            once.push(name);
        }
    }
    once
}
