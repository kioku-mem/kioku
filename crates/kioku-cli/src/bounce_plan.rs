//! What a close of the turn says: the changes of the turn by drawer, which of them are new in the step, and the keys
//! that the notice carries so that the next close knows.

use crate::bounce_keys::{MAX_KEYS, commit_key, file_key, mark_key};
use crate::hook_stop_drawers::Roots;
use crate::transcript::Span;
use std::collections::{BTreeMap, BTreeSet};

/// A file of a batch.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct BatchFile {
    /// Its path inside the folder of the drawer.
    pub(crate) inside: String,
    /// Its name as it was written.
    pub(crate) name: String,
    /// Its key.
    pub(crate) key: String,
}

/// The files of one drawer that the turn wrote: two or more, distinct once their links are resolved.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Batch {
    /// The id of the drawer.
    pub(crate) drawer: String,
    /// The files, in the order of their paths.
    pub(crate) files: Vec<BatchFile>,
}

/// What counts as work done in the turn.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Change {
    /// A commit in a drawer.
    Commit {
        /// The id of the drawer.
        drawer: String,
    },
    /// Two or more files of a drawer.
    Batch(Batch),
}

/// What the notice says of one change.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Fact {
    /// A commit in a drawer.
    Commit {
        /// The id of the drawer.
        drawer: String,
    },
    /// The new files of a batch.
    Batch {
        /// The id of the drawer.
        drawer: String,
        /// How many new files.
        count: usize,
        /// Their names, in order.
        names: Vec<String>,
    },
}

/// What a close of the turn bounces.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Notice {
    /// What it says.
    pub(crate) facts: Vec<Fact>,
    /// Changes that are new and that do not fit in the keys of one notice, which it only counts.
    pub(crate) left_out: usize,
    /// The keys that it carries, at most `MAX_KEYS`.
    pub(crate) keys: Vec<String>,
}

/// The changes of the turn: a commit for each drawer where one was made, and a batch for each drawer where two or more
/// distinct files were written. A path that belongs to no drawer the caller sees counts for nothing.
pub(crate) fn changes(span: &Span, roots: &Roots) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    let mut committed: BTreeSet<String> = BTreeSet::new();
    for folder in &span.commits {
        if let Some(place) = roots.place(folder)
            && committed.insert(place.drawer.clone())
        {
            out.push(Change::Commit {
                drawer: place.drawer,
            });
        }
    }
    let mut order: Vec<String> = Vec::new();
    let mut by_drawer: BTreeMap<String, BTreeMap<std::path::PathBuf, BatchFile>> = BTreeMap::new();
    for path in &span.writes {
        let Some(place) = roots.place(path) else {
            continue;
        };
        if place.inside.is_empty() {
            continue;
        }
        if !by_drawer.contains_key(&place.drawer) {
            order.push(place.drawer.clone());
        }
        let key = file_key(&place.drawer, &place.folder, &place.inside);
        by_drawer.entry(place.drawer).or_default().insert(
            place.identity,
            BatchFile {
                inside: place.inside,
                name: place.name,
                key,
            },
        );
    }
    for drawer in order {
        let Some(files) = by_drawer.remove(&drawer) else {
            continue;
        };
        if files.len() >= 2 {
            let mut files: Vec<BatchFile> = files.into_values().collect();
            files.sort_by(|a, b| a.inside.cmp(&b.inside));
            out.push(Change::Batch(Batch { drawer, files }));
        }
    }
    out
}

struct Item {
    fact: Fact,
    keys: Vec<String>,
    mark: Option<String>,
}

/// The notice for the changes that are new in the step: a commit is new when its key was not bounced; a batch is new
/// when its drawer has no mark and some of its files were not bounced, and only the new files are named. With more
/// keys than `MAX_KEYS` the batches carry a mark for their drawer instead of the keys of their files, and then a drawer
/// with a mark does not bounce by batch again in the step. `None` when nothing is new.
pub(crate) fn plan(changes: Vec<Change>, bounced: &BTreeSet<String>) -> Option<Notice> {
    let mut items: Vec<Item> = Vec::new();
    for change in changes {
        match change {
            Change::Commit { drawer } => {
                let key = commit_key(&drawer);
                if !bounced.contains(&key) {
                    items.push(Item {
                        fact: Fact::Commit { drawer },
                        keys: vec![key],
                        mark: None,
                    });
                }
            }
            Change::Batch(batch) => {
                let mark = mark_key(&batch.drawer);
                let fresh: Vec<&BatchFile> = batch
                    .files
                    .iter()
                    .filter(|file| !bounced.contains(&file.key))
                    .collect();
                if bounced.contains(&mark) || fresh.is_empty() {
                    continue;
                }
                items.push(Item {
                    keys: fresh.iter().map(|file| file.key.clone()).collect(),
                    fact: Fact::Batch {
                        drawer: batch.drawer.clone(),
                        count: fresh.len(),
                        names: fresh.iter().map(|file| file.name.clone()).collect(),
                    },
                    mark: Some(mark),
                });
            }
        }
    }
    if items.is_empty() {
        return None;
    }
    let total: usize = items.iter().map(|item| item.keys.len()).sum();
    if total > MAX_KEYS {
        for item in &mut items {
            if let Some(mark) = &item.mark {
                item.keys = vec![mark.clone()];
            }
        }
    }
    let mut used = 0_usize;
    let (mut facts, mut keys) = (Vec::new(), Vec::new());
    let mut left_out = 0_usize;
    for item in items {
        let fits = used.checked_add(item.keys.len()).filter(|n| *n <= MAX_KEYS);
        match fits {
            Some(n) if left_out == 0 => {
                used = n;
                keys.extend(item.keys);
                facts.push(item.fact);
            }
            _ => left_out = left_out.saturating_add(1),
        }
    }
    Some(Notice {
        facts,
        left_out,
        keys,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(drawer: &str) -> Change {
        Change::Commit {
            drawer: drawer.to_owned(),
        }
    }

    fn batch(drawer: &str, count: usize) -> Change {
        Change::Batch(Batch {
            drawer: drawer.to_owned(),
            files: (0..count)
                .map(|n| BatchFile {
                    inside: format!("f{n}.rs"),
                    name: format!("f{n}.rs"),
                    key: file_key(drawer, ".", &format!("f{n}.rs")),
                })
                .collect(),
        })
    }

    // the keys of a notice are never more than 50: what does not fit is counted, not kept.
    #[test]
    fn a_notice_never_carries_more_than_fifty_keys() {
        let sixty: Vec<Change> = (0..60).map(|n| commit(&format!("d{n}"))).collect();
        let notice = plan(sixty, &BTreeSet::new()).expect("news");
        assert_eq!(notice.keys.len(), MAX_KEYS);
        assert_eq!(notice.facts.len(), MAX_KEYS);
        assert_eq!(notice.left_out, 10);
    }

    // with more than 50 new files the batches carry one mark per drawer; with exactly 50 they carry their files.
    #[test]
    fn marks_come_instead_of_files_only_over_fifty() {
        let fifty = plan(vec![batch("a", 30), batch("b", 20)], &BTreeSet::new()).expect("news");
        assert_eq!(fifty.keys.len(), 50);
        assert!(!fifty.keys.contains(&mark_key("a")));
        let over = plan(vec![batch("a", 30), batch("b", 21)], &BTreeSet::new()).expect("news");
        assert_eq!(over.keys, vec![mark_key("a"), mark_key("b")]);
        assert_eq!(over.left_out, 0);
    }

    // a drawer with a mark does not bounce by batch again, and a commit of it does.
    #[test]
    fn a_mark_covers_the_batches_of_its_drawer_and_not_its_commits() {
        let bounced: BTreeSet<String> = [mark_key("a")].into_iter().collect();
        assert_eq!(plan(vec![batch("a", 3)], &bounced), None);
        let found = plan(vec![batch("a", 3), commit("a")], &bounced).expect("the commit is news");
        assert_eq!(
            found.facts,
            vec![Fact::Commit {
                drawer: "a".to_owned()
            }]
        );
        let seen: BTreeSet<String> = [commit_key("a")].into_iter().collect();
        assert_eq!(plan(vec![commit("a")], &seen), None);
    }
}
