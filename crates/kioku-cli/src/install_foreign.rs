//! A Kioku that this installer did not put: hooks that somebody pasted from `kioku admin hookup`, or that another build of the
//! program wrote. A command is a hook of Kioku when the program it starts is called `kioku` and its words are `hook`, a
//! platform and a moment, whatever comes before it (the variables of who calls) and whatever folder the program is in. An
//! entry that is a hook of Kioku, that is not equal to one that the installer writes and whose fingerprint is not in the
//! manifest is foreign. This code never says what an entry holds: it says how many there are.

use crate::admin_detect::platforms;
use crate::install_file::{Body, Target, Want};
use crate::install_other::{Watch, commands};
use crate::install_sha::of_value;
use crate::uninstall_manifest::Loaded;
use serde_json::{Map, Value};
use std::path::Path;

/// The name that the program of Kioku has in any folder.
const PROGRAM: &str = "kioku";
/// The word after the program in a command that starts a hook.
const HOOK: &str = "hook";

/// What a look at a file found.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// The commands that start a hook of Kioku, in entries that are foreign.
    pub(crate) foreign: usize,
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
    /// Only hooks of Kioku, so many.
    Foreign(usize),
    /// A hook of Kioku and something else.
    Mixed,
}

pub(crate) fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Whether a command starts a hook of Kioku: after the variables, if any, a program called `kioku`, the word `hook`, a platform
/// and a moment. What comes after the moment is not looked at: the installer puts there the answer for a program that is
/// not found.
pub(crate) fn is_hook_command(command: &str) -> bool {
    let mut words = command
        .split_whitespace()
        .skip_while(|word| is_assignment(word));
    let program = words.next().and_then(|word| word.rsplit('/').next());
    let rest: Vec<&str> = words.take(3).collect();
    program == Some(PROGRAM)
        && match rest.as_slice() {
            [HOOK, platform, _moment] => platforms().iter().any(|known| known.name == *platform),
            _ => false,
        }
}

/// Whether an entry of a list holds hooks of Kioku and nothing else.
pub(crate) fn only_hooks(item: &Value) -> bool {
    let mut all = Vec::new();
    commands(item, &mut all);
    !all.is_empty() && all.iter().all(|command| is_hook_command(command))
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
        let mine = all
            .iter()
            .filter(|command| is_hook_command(command))
            .count();
        match (mine, all.len()) {
            (0, _) => Class::Other,
            (some, total) if some == total => Class::Foreign(some),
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
                Class::Foreign(count) => {
                    below.foreign = below.foreign.saturating_add(count);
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
            Want::Keys { pairs, .. } => wanted.extend(pairs.iter().map(|(_, value)| value)),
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
        format!(
            "has hooks of a Kioku that this installer did not put: {} found; the installer adds nothing beside them\nhint: run again with --adopt to replace them with the ones of the installer; a copy of the file is kept first",
            found.foreign
        )
    })
}

/// What a plan or a run says of the hooks that it replaces.
pub(crate) fn said(count: usize) -> String {
    let word = if count == 1 { "hook" } else { "hooks" };
    format!("adopt {count} {word}")
}
