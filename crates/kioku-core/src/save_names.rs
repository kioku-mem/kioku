//! The lines that follow the answer of `save` and `supersede`: what the memory names, by `--thing` and by its words, and the
//! names it holds that several things share, with the forms that pick one.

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
        "not counted, a name that several things share: {}; pick one with: kioku wire {memory} --thing \"{name}:<kind>\" or --thing \"{at}\"\n",
        names.join(" | ")
    ))
}

/// The `names:` line, with what `--thing` said first and then what the words name, each thing once, or where it looked when
/// there is none; and the line of the names that several things share when there are any. When reading the words failed and
/// `--thing` said nothing, there is no `names:` line: the note of the failure says it.
#[must_use]
pub fn names_lines(memory: i64, by_hand: &[WiredThing], found: &TextThings) -> String {
    let mut said: Vec<(&String, Option<&String>, &String)> = Vec::new();
    let hand = by_hand
        .iter()
        .map(|thing| (&thing.name, thing.kind.as_ref(), &thing.drawer));
    let words = found.named.iter().map(
        |TextThing {
             name, kind, drawer, ..
         }| (name, kind.as_ref(), drawer),
    );
    for thing in hand.chain(words) {
        if !said.contains(&thing) {
            said.push(thing);
        }
    }
    let mut text = if said.is_empty() {
        if found.looked.is_empty() {
            String::new()
        } else {
            format!(
                "names: none of its words is a thing of {}\n",
                found.looked.join(" or of ")
            )
        }
    } else {
        let listed: Vec<String> = said
            .iter()
            .map(|(name, kind, _)| format!("{} ({})", escape_line(name), kind_of(*kind)))
            .collect();
        format!("names: {}\n", listed.join(", "))
    };
    if let Some(line) = shared_line(memory, found) {
        text.push_str(&line);
    }
    text
}
