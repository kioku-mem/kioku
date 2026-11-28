//! What texts cite: the ids of tasks and the numbers of memories that are written in the memories that are current and
//! in the why, the description and the notes of the tasks that are not closed, and that no task or memory has.

use crate::corpus::MemoryRow;
use crate::error::Result;
use crate::look;
use crate::review::{Asked, fix_memory, ordered};
use crate::review_cites_scan::{cited_ids, cited_numbers};
use crate::review_typos::within;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

/// Where a text is, in the order its cases are told: the memories by number, then the tasks by id.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Place {
    Memory(i64),
    Why(String),
    Description(String),
    Note(String, i64),
}

/// How the cases are put in order: memories before tasks, then the number or the id, the part of the task, and the
/// place in the text where the thing is cited.
type Order = (u8, i64, String, u8, i64, usize);

impl Place {
    fn order(&self, at: usize) -> Order {
        match self {
            Self::Memory(number) => (0, *number, String::new(), 0, 0, at),
            Self::Why(task) => (1, 0, task.clone(), 0, 0, at),
            Self::Description(task) => (1, 0, task.clone(), 1, 0, at),
            Self::Note(task, note) => (1, 0, task.clone(), 2, *note, at),
        }
    }

    fn words(&self) -> String {
        match self {
            Self::Memory(number) => format!("#{number}"),
            Self::Why(task) => format!("the why of {task}"),
            Self::Description(task) => format!("the description of {task}"),
            Self::Note(task, _) => format!("a note of {task}"),
        }
    }
}

/// A text that cites things, with the owner of the memory when it is one.
struct Text {
    place: Place,
    owner: Option<String>,
    drawer: String,
    body: String,
}

fn task_texts(conn: &Connection, drawer: &str) -> Result<Vec<Text>> {
    let mut found = Vec::new();
    let mut tasks = conn.prepare(
        "SELECT id, why, description FROM task WHERE drawer = ?1 AND state <> 'closed' ORDER BY id",
    )?;
    let rows = tasks
        .query_map([drawer], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for (id, why, description) in rows {
        found.push(text_of(Place::Why(id.clone()), drawer, why));
        if let Some(description) = description {
            found.push(text_of(Place::Description(id), drawer, description));
        }
    }
    let mut notes = conn.prepare(
        "SELECT n.task, n.id, n.text FROM task_note AS n JOIN task AS t ON t.id = n.task \
         WHERE t.drawer = ?1 AND t.state <> 'closed' ORDER BY n.id",
    )?;
    let rows = notes
        .query_map([drawer], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for (task, note, text) in rows {
        found.push(text_of(Place::Note(task, note), drawer, text));
    }
    Ok(found)
}

fn text_of(place: Place, drawer: &str, text: String) -> Text {
    Text {
        place,
        owner: None,
        drawer: drawer.to_owned(),
        body: text,
    }
}

/// What the database has, asked once for each id or number and remembered.
struct Exists<'a> {
    conn: &'a Connection,
    tasks: HashMap<String, bool>,
    memories: HashMap<i64, bool>,
}

impl Exists<'_> {
    fn task(&mut self, id: &str) -> Result<bool> {
        if let Some(known) = self.tasks.get(id) {
            return Ok(*known);
        }
        let found: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM task WHERE id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        self.tasks.insert(id.to_owned(), found);
        Ok(found)
    }

    fn memory(&mut self, number: i64) -> Result<bool> {
        if let Some(known) = self.memories.get(&number) {
            return Ok(*known);
        }
        let found: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM memory WHERE id = ?1)",
            [number],
            |row| row.get(0),
        )?;
        self.memories.insert(number, found);
        Ok(found)
    }
}

/// The task that a missing id looks like: one of the same drawer and length, a key or two away, the closest, and the
/// lowest id when two are as close. Only tasks of the drawers that are looked at are taken.
fn maybe(known: &HashMap<String, Vec<String>>, missing: &str) -> Option<String> {
    let drawer = missing.get(..missing.len().checked_sub(5)?)?;
    let letters: Vec<char> = missing.chars().collect();
    let mut best: Option<(usize, &String)> = None;
    for id in known.get(drawer)? {
        let other: Vec<char> = id.chars().collect();
        let Some(keys) = within(&letters, &other, 2).filter(|_| other.len() == letters.len())
        else {
            continue;
        };
        if best.is_none_or(|(now, _)| keys < now) {
            best = Some((keys, id));
        }
    }
    best.map(|(_, id)| id.clone())
}

fn task_ids(conn: &Connection, drawers: &[String]) -> Result<HashMap<String, Vec<String>>> {
    let mut found = HashMap::new();
    let mut statement = conn.prepare("SELECT id FROM task WHERE drawer = ?1 ORDER BY id")?;
    for drawer in drawers {
        let ids = statement
            .query_map([drawer], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        found.insert(drawer.clone(), ids);
    }
    Ok(found)
}

fn fix_of(asked: &Asked<'_>, text: &Text) -> String {
    match (&text.place, &text.owner) {
        (Place::Memory(number), Some(owner)) => fix_memory(owner, asked.caller, *number),
        (Place::Why(task) | Place::Description(task) | Place::Note(task, _), _) => {
            format!("kioku note {task} <text>")
        }
        (Place::Memory(_), None) => String::new(),
    }
}

/// The lines of one text: each thing it cites that does not exist, once, in the order of the text.
fn lines_of(
    asked: &Asked<'_>,
    text: &Text,
    seen: &mut Exists<'_>,
    known: &HashMap<String, Vec<String>>,
    drawer_ids: &HashSet<String>,
) -> Result<Vec<(Order, String)>> {
    let mut cited: Vec<(usize, String, bool)> = cited_ids(&text.body, drawer_ids)
        .into_iter()
        .map(|(at, id)| (at, id, true))
        .collect();
    cited.extend(
        cited_numbers(&text.body)
            .into_iter()
            .map(|(at, number)| (at, format!("#{number}"), false)),
    );
    cited.sort_by_key(|(at, _, _)| *at);
    let mut found = Vec::new();
    for (at, name, is_task) in cited {
        let exists = if is_task {
            seen.task(&name)?
        } else {
            seen.memory(name.trim_start_matches('#').parse().unwrap_or(0))?
        };
        if exists {
            continue;
        }
        let near = is_task
            .then(|| maybe(known, &name))
            .flatten()
            .map_or_else(String::new, |id| format!("; maybe {id}?"));
        found.push((
            text.place.order(at),
            format!(
                "{name} in {} does not exist{near} | fix: {}{}",
                text.place.words(),
                fix_of(asked, text),
                asked.tail(&text.drawer)
            ),
        ));
    }
    Ok(found)
}

/// The cited ids and numbers that do not exist, in the texts of the drawers looked at.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn cases(
    conn: &Connection,
    asked: &Asked<'_>,
    drawers: &[String],
    memories: &[(String, Vec<MemoryRow>)],
) -> Result<Vec<String>> {
    let drawer_ids: HashSet<String> = look::all_ids(conn)?.into_iter().collect();
    let known = task_ids(conn, drawers)?;
    let mut seen = Exists {
        conn,
        tasks: HashMap::new(),
        memories: HashMap::new(),
    };
    let mut texts: Vec<Text> = Vec::new();
    for (drawer, rows) in memories {
        texts.extend(rows.iter().map(|row| Text {
            place: Place::Memory(row.id),
            owner: Some(row.owner.clone()),
            drawer: drawer.clone(),
            body: row.text(),
        }));
    }
    for drawer in drawers {
        texts.extend(task_texts(conn, drawer)?);
    }
    let mut found = Vec::new();
    for text in &texts {
        found.extend(lines_of(asked, text, &mut seen, &known, &drawer_ids)?);
    }
    Ok(ordered(found))
}
