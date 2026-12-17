//! A Kioku that this installer did not put: hooks that somebody pasted from `kioku admin hookup`, wrote by hand with guards
//! before them, or that another build of the program wrote. A command is a hook of Kioku when one of its simple commands is:
//! after the variables of who calls, a program called `kioku` in any folder and without its quotes, and the words `hook`, a
//! platform and a moment (`command` and `args` are one simple command). Its other simple commands have to be guards; one
//! that starts another program beside it mixes. An entry that is a hook of Kioku, that is not equal to one that the
//! installer writes and whose fingerprint is not in the manifest is foreign. This code says how many, never what they hold.

use crate::install_agents::platforms;
use crate::install_file::{Body, Target, Want};
use crate::install_other::{Command, Watch, commands};
use crate::install_sha::of_value;
use crate::install_shell::{name, parts};
use crate::uninstall_manifest::Loaded;
use serde_json::{Map, Value};
use std::path::Path;

/// The name that the program of Kioku has in any folder.
const PROGRAM: &str = "kioku";
/// The word after the program in a command that starts a hook.
const HOOK: &str = "hook";
/// The programs that a guard starts: they test, read the input, print or end, and start nothing else.
const GUARDS: [&str; 9] = [
    "[", "test", "cat", "exit", "echo", "printf", "true", "false", ":",
];
/// The variable and the option that say who calls, when a hook says it.
const WHO: &str = "KIOKU_AGENT=";
const AGENT: &str = "--agent";
/// What the hint adds when the installer also writes who calls in the env of the same file.
const ENV: &str = " and into env of the settings, which reaches the whole session";

/// What a look at a file found.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// The commands that start a hook of Kioku, in entries that are foreign.
    pub(crate) foreign: usize,
    /// How many of those set who calls.
    named: usize,
    /// Whether the installer also writes who calls in the env of the same file, which reaches the whole session.
    env: bool,
    /// The entries that hold a hook of Kioku together with other commands.
    pub(crate) mixed: usize,
    /// Whether anything was taken out.
    changed: bool,
}

/// What an entry of a list is.
enum Class {
    /// Not a hook of Kioku.
    Other,
    /// The entry is the one that the installer writes, or the manifest has it.
    Ours,
    /// Only hooks of Kioku: so many, and so many of them set who calls.
    Foreign(usize, usize),
    /// A hook of Kioku and something else.
    Mixed,
}

/// What a hook command is.
#[derive(PartialEq)]
enum Kind {
    /// It does not start a hook of Kioku.
    Other,
    /// It starts a hook of Kioku and only guards beside it; whether it sets who calls.
    Hook(bool),
    /// It starts a hook of Kioku and another program.
    Mixed,
}

/// Whether the words after a program called `kioku` are `hook`, a platform and a moment, whatever comes after the moment.
fn is_hook_words(after: &[String]) -> bool {
    match after {
        [hook, platform, _moment, ..] => {
            hook == HOOK && platforms().iter().any(|known| known.name == platform)
        }
        _ => false,
    }
}

/// What a command is, from its simple commands. A command that is not understood (a quote that is not closed) is not a hook.
fn kind(command: &Command<'_>) -> Kind {
    let Some(all) = command.simple() else {
        return Kind::Other;
    };
    let (mut hook, mut named, mut other) = (false, false, false);
    for (before, program, after) in all.iter().filter_map(|words| parts(words)) {
        if name(program) == PROGRAM && is_hook_words(after) {
            hook = true;
            named |= before.iter().any(|word| word.starts_with(WHO))
                || after.iter().any(|word| word == AGENT);
        } else if !GUARDS.contains(&name(program)) {
            other = true;
        }
    }
    match (hook, other) {
        (false, _) => Kind::Other,
        (true, false) => Kind::Hook(named),
        (true, true) => Kind::Mixed,
    }
}

/// Whether a command starts a hook of Kioku with only guards beside it.
fn is_hook_command(command: &Command<'_>) -> bool {
    matches!(kind(command), Kind::Hook(_))
}

/// Whether an entry of a list holds hooks of Kioku and nothing else.
pub(crate) fn only_hooks(item: &Value) -> bool {
    let mut all = Vec::new();
    commands(item, &mut all);
    !all.is_empty() && all.iter().all(is_hook_command)
}

/// What the installer wants to find in the file, and what the manifest has of it.
struct Ctx<'a> {
    known: &'a [String],
    wanted: Vec<&'a Value>,
}

impl Ctx<'_> {
    fn is_wanted(&self, value: &Value) -> bool {
        self.wanted.contains(&value)
    }

    fn is_ours(&self, value: &Value) -> bool {
        self.is_wanted(value) || self.known.contains(&of_value(value))
    }

    fn class(&self, item: &Value) -> Class {
        if self.is_ours(item) {
            return Class::Ours;
        }
        let mut all = Vec::new();
        commands(item, &mut all);
        let kinds: Vec<Kind> = all.iter().map(kind).collect();
        let named = kinds.iter().filter(|one| **one == Kind::Hook(true)).count();
        let mine = kinds
            .iter()
            .filter(|one| matches!(one, Kind::Hook(_)))
            .count();
        match (mine, kinds.len()) {
            _ if kinds.contains(&Kind::Mixed) => Class::Mixed,
            (0, _) => Class::Other,
            (some, total) if some == total => Class::Foreign(some, named),
            _ => Class::Mixed,
        }
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Array(list) => list.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => false,
    }
}

/// Takes the foreign entries out of the lists below `map`, and the entries that are equal to the ones that the installer writes,
/// which the installer writes again as its own. A list or an object that this leaves empty goes too.
fn strip_map(map: &mut Map<String, Value>, ctx: &Ctx<'_>, found: &mut Found) {
    let names: Vec<String> = map.keys().cloned().collect();
    for name in names {
        let Some(inner) = map.get_mut(&name) else {
            continue;
        };
        if ctx.is_ours(inner) {
            continue;
        }
        let mut below = Found::default();
        match inner {
            Value::Object(object) => strip_map(object, ctx, &mut below),
            Value::Array(list) => list.retain(|item| match ctx.class(item) {
                Class::Foreign(count, setting) => {
                    below.foreign = below.foreign.saturating_add(count);
                    below.named = below.named.saturating_add(setting);
                    below.changed = true;
                    false
                }
                Class::Mixed => {
                    below.mixed = below.mixed.saturating_add(1);
                    true
                }
                Class::Ours | Class::Other if ctx.is_wanted(item) => {
                    below.changed = true;
                    false
                }
                Class::Ours | Class::Other => true,
            }),
            _ => {}
        }
        found.foreign = found.foreign.saturating_add(below.foreign);
        found.named = found.named.saturating_add(below.named);
        found.mixed = found.mixed.saturating_add(below.mixed);
        found.changed |= below.changed;
        if below.changed && is_empty(inner) {
            map.shift_remove(&name);
        }
    }
}

/// Takes away the objects of `place` that are empty, going up.
fn prune(map: &mut Map<String, Value>, place: &[String]) {
    let Some((first, rest)) = place.split_first() else {
        return;
    };
    let Some(Value::Object(inner)) = map.get_mut(first) else {
        return;
    };
    prune(inner, rest);
    if inner.is_empty() {
        map.shift_remove(first);
    }
}

/// The object at `place`, from the top.
fn object_at<'a>(
    root: &'a mut Map<String, Value>,
    place: &[String],
) -> Option<&'a mut Map<String, Value>> {
    let mut object = root;
    for name in place {
        object = object.get_mut(name)?.as_object_mut()?;
    }
    Some(object)
}

/// Looks for the foreign entries in the places of the file where the hooks are, and takes them out of `root`, with the
/// entries that are equal to the ones that the installer writes, so that it writes them again as its own. A file that does not
/// hold hooks has none. Says how many commands and how many mixed entries it found.
pub(crate) fn strip(root: &mut Map<String, Value>, target: &Target) -> Found {
    let mut found = Found::default();
    let (Watch::Hooks(place), Body::Json(wants), true) =
        (&target.watch, &target.body, target.hooks)
    else {
        return found;
    };
    let mut wanted = Vec::new();
    for want in wants {
        match want {
            Want::Keys { pairs, .. } => {
                found.env |= pairs
                    .iter()
                    .any(|(name, _)| WHO.strip_suffix('=') == Some(name.as_str()));
                wanted.extend(pairs.iter().map(|(_, value)| value));
            }
            Want::Items { items, .. } => wanted.extend(items.iter()),
        }
    }
    let ctx = Ctx {
        known: &target.known,
        wanted,
    };
    if let Some(inside) = object_at(root, place) {
        strip_map(inside, &ctx, &mut found);
    }
    if found.changed {
        prune(root, place);
    }
    found
}

/// What the manifest holds of a file: the fingerprints of its entries.
pub(crate) fn known_in(loaded: Option<&Loaded>, path: &Path) -> Vec<String> {
    loaded
        .into_iter()
        .flat_map(|manifest| &manifest.records)
        .filter(|record| record.path == path)
        .flat_map(|record| record.entries.iter().map(|entry| entry.sha.clone()))
        .collect()
}

/// The cause that stops the run for a file, if one does: entries that mix a hook of Kioku with other commands, always, and
/// foreign hooks when the owner did not say `--adopt`. It says how many, never what they hold.
pub(crate) fn stops(found: &Found, adopt: bool) -> Option<String> {
    if found.mixed > 0 {
        return Some(format!(
            "has entries that hold a hook of Kioku together with other commands: {} found; the installer does not take an entry apart\nhint: take the hook of Kioku out of each one by hand",
            found.mixed
        ));
    }
    (found.foreign > 0 && !adopt).then(|| {
        let env = if found.env { ENV } else { "" };
        let who = if found.named == 0 {
            format!(
                "\nhint: none of them says who calls (KIOKU_AGENT or --agent), so it comes from outside, as from a launcher; with --adopt the installer writes who calls into each hook{env}"
            )
        } else {
            String::new()
        };
        format!(
            "has hooks of a Kioku that this installer did not put: {} found; the installer adds nothing beside them\nhint: run again with --adopt to replace them with the ones of the installer; a copy of the file is kept first{who}",
            found.foreign
        )
    })
}

/// What a plan or a run says of the hooks that it replaces.
pub(crate) fn said(count: usize) -> String {
    let word = if count == 1 { "hook" } else { "hooks" };
    format!("adopt {count} {word}")
}
