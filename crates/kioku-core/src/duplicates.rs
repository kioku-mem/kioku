//! Pairs of alike memories or alike live tasks inside each drawer, found by words with the measure and the language
//! of the house.

use crate::alike::{self, Numbers};
use crate::connection::Store;
use crate::corpus::{self, MemoryRow};
use crate::error::Result;
use crate::language::{self, Language};
use crate::look;
use crate::search::Scope;
use crate::stems;
use crate::task_words::Likeness;
use rusqlite::Connection;
use std::collections::HashMap;

/// How many pairs, or how many cases of each section, a look shows when the caller does not say.
pub const DEFAULT_LIMIT: usize = 20;

/// What to look for and where.
#[derive(Clone, Copy, Debug)]
pub struct DuplicatesLook<'a> {
    /// Where to look.
    pub scope: Scope<'a>,
    /// Whether to look at the live tasks instead of the current memories.
    pub tasks: bool,
}

/// One side of a pair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Party {
    /// How it is named: `#<number>` for a memory, the id for a task.
    pub label: String,
    /// Its title, as written.
    pub title: String,
    /// Whether it is a task that waits for the owner of the house.
    pub for_owner: bool,
}

/// Two memories or two tasks of a drawer that are alike.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlikePair {
    /// The drawer they are in.
    pub drawer: String,
    /// The memory with the lower number, or the task opened first.
    pub first: Party,
    /// The other one.
    pub second: Party,
    /// How much of the shorter text they share, from 0 to 100; 100 when their titles say the same.
    pub percent: u64,
}

/// The pairs a look found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Duplicates {
    /// The drawer that was looked at, or `None` for every drawer.
    pub drawer: Option<String>,
    /// Every pair, the most alike first.
    pub pairs: Vec<AlikePair>,
}

/// A pair of memories of one drawer, by their places in the list that was read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MemoryPair {
    /// The place of the memory with the lower number.
    pub first: usize,
    /// The place of the other one.
    pub second: usize,
    /// How much of the shorter text they share.
    pub percent: u64,
}

fn percent(shared: usize, shortest: usize) -> u64 {
    let whole = u64::try_from(shared).unwrap_or(0).saturating_mul(100);
    whole
        .checked_div(u64::try_from(shortest).unwrap_or(0))
        .unwrap_or(0)
}

fn words_of(numbers: &mut Numbers, text: &str, language: Language) -> Vec<u32> {
    numbers.of(&stems::words(text, language))
}

/// Memories whose titles have words and the same words are alike, whatever their bodies say.
fn same_titles(titles: &[Vec<u32>]) -> Vec<(usize, usize)> {
    let mut groups: HashMap<&[u32], Vec<usize>> = HashMap::new();
    for (place, words) in titles.iter().enumerate() {
        if !words.is_empty() {
            groups.entry(words.as_slice()).or_default().push(place);
        }
    }
    let mut pairs = Vec::new();
    for places in groups.values() {
        for (at, first) in places.iter().enumerate() {
            pairs.extend(
                places
                    .iter()
                    .skip(at.saturating_add(1))
                    .map(|second| (*first, *second)),
            );
        }
    }
    pairs
}

/// The pairs of alike memories among `rows`, the most alike first and then by number.
pub(crate) fn memory_pairs(rows: &[MemoryRow], language: Language) -> Vec<MemoryPair> {
    let mut numbers = Numbers::default();
    let texts: Vec<Vec<u32>> = rows
        .iter()
        .map(|row| words_of(&mut numbers, &row.text(), language))
        .collect();
    let titles: Vec<Vec<u32>> = rows
        .iter()
        .map(|row| words_of(&mut numbers, &row.title, language))
        .collect();
    let mut best: HashMap<(usize, usize), u64> = HashMap::new();
    for found in alike::pairs(&texts, alike::needed_for_memories) {
        let likeness = Likeness {
            shared: found.shared,
            shortest: found.shortest,
            longest: found.longest,
        };
        if likeness.reaches_drawer_floor() {
            best.insert(
                (found.first, found.second),
                percent(found.shared, found.shortest),
            );
        }
    }
    for pair in same_titles(&titles) {
        best.insert(pair, 100);
    }
    let mut pairs: Vec<MemoryPair> = best
        .into_iter()
        .map(|((first, second), percent)| MemoryPair {
            first,
            second,
            percent,
        })
        .collect();
    pairs.sort_by_key(|pair| (std::cmp::Reverse(pair.percent), pair.first, pair.second));
    pairs
}

/// A pair with the keys that put it in order among the pairs of other drawers.
struct Ordered {
    keys: ((String, i64), (String, i64)),
    pair: AlikePair,
}

fn memory_label(row: &MemoryRow) -> Party {
    Party {
        label: format!("#{}", row.id),
        title: row.title.clone(),
        for_owner: false,
    }
}

fn memories_of(conn: &Connection, language: Language, drawer: &str) -> Result<Vec<Ordered>> {
    let rows = corpus::current_memories(conn, drawer)?;
    let mut found = Vec::new();
    for pair in memory_pairs(&rows, language) {
        let (Some(first), Some(second)) = (rows.get(pair.first), rows.get(pair.second)) else {
            continue;
        };
        found.push(Ordered {
            keys: ((String::new(), first.id), (String::new(), second.id)),
            pair: AlikePair {
                drawer: drawer.to_owned(),
                first: memory_label(first),
                second: memory_label(second),
                percent: pair.percent,
            },
        });
    }
    Ok(found)
}

/// A live task as the look reads it.
struct TaskRow {
    id: String,
    title: String,
    for_owner: bool,
    key: (String, i64),
}

fn live_tasks(conn: &Connection, drawer: &str) -> Result<Vec<TaskRow>> {
    let mut statement = conn.prepare(
        "SELECT id, title, for_owner, created_at, rowid FROM task \
         WHERE drawer = ?1 AND state <> 'closed' AND area = 0 ORDER BY created_at, rowid",
    )?;
    let rows = statement
        .query_map([drawer], |row| {
            Ok(TaskRow {
                id: row.get(0)?,
                title: row.get(1)?,
                for_owner: row.get::<_, i64>(2)? != 0,
                key: (row.get(3)?, row.get(4)?),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn tasks_of(conn: &Connection, language: Language, drawer: &str) -> Result<Vec<Ordered>> {
    let rows = live_tasks(conn, drawer)?;
    let mut numbers = Numbers::default();
    let titles: Vec<Vec<u32>> = rows
        .iter()
        .map(|row| words_of(&mut numbers, &row.title, language))
        .collect();
    let mut found = Vec::new();
    for pair in alike::pairs(&titles, alike::needed_for_tasks) {
        let likeness = Likeness {
            shared: pair.shared,
            shortest: pair.shortest,
            longest: pair.longest,
        };
        let (Some(first), Some(second)) = (rows.get(pair.first), rows.get(pair.second)) else {
            continue;
        };
        if likeness.alike() {
            found.push(Ordered {
                keys: (first.key.clone(), second.key.clone()),
                pair: AlikePair {
                    drawer: drawer.to_owned(),
                    first: task_party(first),
                    second: task_party(second),
                    percent: percent(pair.shared, pair.shortest),
                },
            });
        }
    }
    Ok(found)
}

fn task_party(row: &TaskRow) -> Party {
    Party {
        label: row.id.clone(),
        title: row.title.clone(),
        for_owner: row.for_owner,
    }
}

impl Store {
    /// Looks for the pairs of alike current memories, or of alike live tasks when the look says so, inside each
    /// drawer of the scope. Nothing is written. An agent tied to some drawers sees only those.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, the language of the house is a word this program does
    /// not know, or the drawer cannot be used.
    pub fn duplicates(&mut self, caller: &str, request: &DuplicatesLook<'_>) -> Result<Duplicates> {
        let agent = self.agent(caller)?;
        self.read_only(|conn| {
            let language = language::current(conn)?;
            let drawers = look::drawers(conn, &agent, request.scope)?;
            let mut found: Vec<Ordered> = Vec::new();
            for id in &drawers.ids {
                found.extend(if request.tasks {
                    tasks_of(conn, language, id)?
                } else {
                    memories_of(conn, language, id)?
                });
            }
            found.sort_by(|a, b| {
                b.pair
                    .percent
                    .cmp(&a.pair.percent)
                    .then_with(|| a.keys.cmp(&b.keys))
            });
            Ok(Duplicates {
                drawer: drawers.label,
                pairs: found.into_iter().map(|ordered| ordered.pair).collect(),
            })
        })
    }
}
