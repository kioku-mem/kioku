//! The lines that follow the answer of `save` and `supersede`: what the memory was wired to, by `--thing` and by its words, and
//! the names it holds that several things share, with the forms that pick one.

use crate::map_declare::WiredThing;
use crate::map_text::{TextThing, TextThings};
use crate::render::escape_line;

fn kind_of(kind: Option<&String>) -> &str {
    kind.map_or("no kind", String::as_str)
}

fn shared_line(memory: i64, found: &TextThings) -> Option<String> {
    let first = found.shared.first()?;
    let names: Vec<String> = found
        .shared
        .iter()
        .map(|shared| {
            let things: Vec<String> = shared
                .things
                .iter()
                .map(|thing| format!("{} in {}", kind_of(thing.kind.as_ref()), thing.drawer))
                .collect();
            format!("{} ({})", escape_line(&shared.name), things.join(", "))
        })
        .collect();
    let name = if found.shared.len() == 1 {
        escape_line(&first.name)
    } else {
        "<name>".to_owned()
    };
    let at = format!("{name}@<drawer>");
    Some(format!(
        "not wired, a name that several things share: {}; pick one with: kioku wire {memory} --thing \"{name}:<kind>\" or --thing \"{at}\"\n",
        names.join(" | ")
    ))
}

/// The `names:` line, with what `--thing` wired first and then what the words wired, each thing once, and the line of the
/// names that several things share when there are any.
#[must_use]
pub fn names_lines(memory: i64, by_hand: &[WiredThing], found: &TextThings) -> String {
    let mut said: Vec<(String, Option<String>, String)> = by_hand
        .iter()
        .map(|thing| (thing.name.clone(), thing.kind.clone(), thing.drawer.clone()))
        .collect();
    for TextThing {
        name, kind, drawer, ..
    } in &found.named
    {
        if !said
            .iter()
            .any(|(one, _, place)| one == name && place == drawer)
        {
            said.push((name.clone(), kind.clone(), drawer.clone()));
        }
    }
    let mut text = if said.is_empty() {
        "names: none of its words is a thing of the map\n".to_owned()
    } else {
        let listed: Vec<String> = said
            .iter()
            .map(|(name, kind, _)| format!("{} ({})", escape_line(name), kind_of(kind.as_ref())))
            .collect();
        format!("names: {}\n", listed.join(", "))
    };
    if let Some(line) = shared_line(memory, found) {
        text.push_str(&line);
    }
    text
}
