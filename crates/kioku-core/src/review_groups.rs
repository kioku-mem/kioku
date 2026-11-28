//! The memories that say the same, together in groups: if A is alike to B and B to C, the three are one case.

use crate::corpus::MemoryRow;
use crate::duplicates::memory_pairs;
use crate::render_duplicates::short_title;
use crate::review::{Asked, ordered};

/// The most numbers a line of a group shows.
const SHOWN: usize = 6;

/// The root of the group that `place` is in, found through the parents, and shortening the way as it goes.
fn root(parents: &mut [usize], place: usize) -> usize {
    let mut at = place;
    while let Some(parent) = parents.get(at).copied().filter(|parent| *parent != at) {
        let grand = parents.get(parent).copied().unwrap_or(parent);
        if let Some(slot) = parents.get_mut(at) {
            *slot = grand;
        }
        at = grand;
    }
    at
}

fn line(asked: &Asked<'_>, drawer: &str, rows: &[MemoryRow], members: &[usize]) -> Option<String> {
    let first = rows.get(*members.first()?)?;
    let numbers: Vec<String> = members
        .iter()
        .take(SHOWN)
        .filter_map(|place| rows.get(*place))
        .map(|row| row.id.to_string())
        .collect();
    let more = if members.len() > SHOWN { ", ..." } else { "" };
    Some(format!(
        "#{}{more} | {} | {} memories{}",
        numbers.join(", #"),
        short_title(&first.title),
        members.len(),
        asked.tail(drawer)
    ))
}

/// The groups of one drawer, each as `(size, lowest number, line)`.
fn groups_of(
    asked: &Asked<'_>,
    drawer: &str,
    rows: &[MemoryRow],
) -> Vec<((std::cmp::Reverse<usize>, i64), String)> {
    let mut parents: Vec<usize> = (0..rows.len()).collect();
    let pairs = memory_pairs(rows, asked.language);
    for pair in &pairs {
        let (one, other) = (
            root(&mut parents, pair.first),
            root(&mut parents, pair.second),
        );
        if let Some(slot) = parents.get_mut(other.max(one)) {
            *slot = other.min(one);
        }
    }
    let mut members: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();
    for pair in &pairs {
        for place in [pair.first, pair.second] {
            let at = root(&mut parents, place);
            let group = members.entry(at).or_default();
            if !group.contains(&place) {
                group.push(place);
            }
        }
    }
    members
        .into_values()
        .filter_map(|mut group| {
            group.sort_unstable();
            let lowest = rows.get(*group.first()?)?.id;
            let text = line(asked, drawer, rows, &group)?;
            Some(((std::cmp::Reverse(group.len()), lowest), text))
        })
        .collect()
}

/// The groups of every drawer, the biggest first and then by their lowest number.
pub(crate) fn cases(asked: &Asked<'_>, memories: &[(String, Vec<MemoryRow>)]) -> Vec<String> {
    ordered(
        memories
            .iter()
            .flat_map(|(drawer, rows)| groups_of(asked, drawer, rows))
            .collect(),
    )
}
