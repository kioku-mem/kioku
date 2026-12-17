//! The one line of what is common in the opening: an area, or up to three by name when there are several and a count of
//! the others, and always whole the commands at its end.

use crate::brief_layout::LINE_UNITS;
use crate::common_read::CommonCard;
use crate::render::escape_line;
use crate::render_fit::{Piece, fit, units};
use std::fmt::Write as _;

/// The most areas the line names.
const NAMED: usize = 3;
/// The letters of a name that stay before its dots.
const KEPT_LETTERS: usize = 8;
const DOTS: &str = "...";
const ORDERS: &str = " | kioku show <area> | kioku search looks in them";

/// How many memories an area says it has: `1 memory` or `<n> memories`.
fn memories(count: i64) -> String {
    if count == 1 {
        "1 memory".to_owned()
    } else {
        format!("{count} memories")
    }
}

/// The start of `text` that takes `keep` units or fewer, and the dots.
fn shortened(text: &str, keep: usize) -> String {
    let mut used = 0_usize;
    let mut out = String::new();
    for letter in text.chars() {
        let next = used.saturating_add(letter.len_utf16());
        if next > keep {
            break;
        }
        used = next;
        out.push(letter);
    }
    out.push_str(DOTS);
    out
}

/// The names of the areas as they are written, each cut to the room it has, or `None` when there is not room for
/// `KEPT_LETTERS` letters of each name that does not fit whole.
fn names(areas: &[&CommonCard], room: usize) -> Option<Vec<String>> {
    let whole: Vec<String> = areas.iter().map(|line| escape_line(&line.name)).collect();
    if whole.iter().map(|name| units(name)).sum::<usize>() <= room {
        return Some(whole);
    }
    let mut each = room.checked_div(areas.len()).unwrap_or(0);
    let short: usize = whole
        .iter()
        .map(|name| units(name))
        .filter(|size| *size <= each)
        .sum();
    let long = whole.iter().filter(|name| units(name) > each).count();
    if long > 0 {
        each = room.saturating_sub(short).checked_div(long).unwrap_or(0);
    }
    let mut told = Vec::new();
    for name in &whole {
        if units(name) <= each {
            told.push(name.clone());
            continue;
        }
        let keep = each.saturating_sub(DOTS.len());
        if keep < KEPT_LETTERS {
            return None;
        }
        told.push(shortened(name, keep));
    }
    Some(told)
}

/// The line for several areas: as many as fit, three at most, and the rest counted with the way to read them.
fn several(areas: &[CommonCard], drawer: &str) -> String {
    let most = areas.len().min(NAMED);
    for count in (1..=most).rev() {
        let named: Vec<&CommonCard> = areas.iter().take(count).collect();
        let others = areas.len().saturating_sub(count);
        let counted = if others > 0 {
            format!(", and {others} more: kioku common --drawer {drawer}")
        } else {
            String::new()
        };
        let fixed = named.iter().enumerate().fold(
            units("  common | ")
                .saturating_add(units(&counted))
                .saturating_add(units(ORDERS)),
            |sum, (at, line)| {
                let comma = if at == 0 { 0 } else { 2 };
                sum.saturating_add(comma).saturating_add(units(&format!(
                    " {} ({})",
                    line.id,
                    memories(line.memories)
                )))
            },
        );
        let Some(told) = names(&named, LINE_UNITS.saturating_sub(fixed)) else {
            if count > 1 {
                continue;
            }
            return one_of_many(named.first().copied(), &counted);
        };
        let mut text = String::from("  common | ");
        for (at, (line, name)) in named.iter().zip(&told).enumerate() {
            if at > 0 {
                text.push_str(", ");
            }
            write!(text, "{name} {} ({})", line.id, memories(line.memories)).ok();
        }
        text.push_str(&counted);
        text.push_str(ORDERS);
        return text;
    }
    String::new()
}

/// The line when not even one name has room for its letters: the name is cut as far as it has to.
fn one_of_many(line: Option<&CommonCard>, counted: &str) -> String {
    let Some(line) = line else {
        return String::new();
    };
    fit(&[
        Piece::fixed("  common | "),
        Piece::free(&line.name, 1),
        Piece::fixed(format!(
            " {} ({}){counted}{ORDERS}",
            line.id,
            memories(line.memories)
        )),
    ])
}

/// Writes the line of what is common to the drawer `drawer`: nothing when no area has a memory that counts.
pub(crate) fn common(out: &mut Vec<String>, areas: &[CommonCard], drawer: &str) {
    match areas {
        [] => {}
        [one] => out.push(fit(&[
            Piece::fixed("  common | "),
            Piece::free(&one.name, 1),
            Piece::fixed(format!(
                " | {} | drawer {} | {} | kioku show {} | kioku search looks in it",
                one.id,
                one.drawer,
                memories(one.memories),
                one.id
            )),
        ])),
        [_, _] => {
            let mut pieces = vec![Piece::fixed("  common | ")];
            for (at, line) in areas.iter().enumerate() {
                let comma = if at == 0 { "" } else { ", " };
                pieces.push(Piece::fixed(comma));
                pieces.push(Piece::free(&line.name, 1));
                pieces.push(Piece::fixed(format!(
                    " {} ({})",
                    line.id,
                    memories(line.memories)
                )));
            }
            pieces.push(Piece::fixed(ORDERS));
            out.push(fit(&pieces));
        }
        many => out.push(several(many, drawer)),
    }
}
