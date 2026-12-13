//! What `kioku session close` asks before it archives. It lists, numbered and each with the command that settles it,
//! the pending lines of the session and the task the session holds when the caller wrote nothing on it since the
//! session began; while one is there it archives nothing and stops with status 4. The agreements that did not reach a
//! task are told and do not stop it. The session began at its first take in the database or, when it took nothing,
//! at the take that made the task active. A note (also the one that parks), a memory that is not an agreement, and a
//! close count as written.

use crate::failure::{ASKED, Failure};
use crate::notes::say;
use crate::nucleus::{Kind, Line, Notes};
use crate::nucleus_disk::Folder;
use crate::nucleus_memory;
use crate::session::declared_agent;
use crate::session_fit::quoted;
use kioku_core::render::escape_line;
use kioku_core::{AgentKind, Store};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

const OPEN_WHY: &str = "left to check at the end of a session";
const WHERE: &str = "'<where it stands>'";

/// What the database says about the session, when it answers.
struct Looked {
    /// The task the session holds with nothing written on it: its id, its title and when the session began.
    task: Option<(String, String, String)>,
    /// The keys of the agreements that are kept as a memory of a task.
    kept: Vec<String>,
    /// Whether the caller writes memories, so that an agreement can be kept.
    writes: bool,
}

const HELD: &str =
    "SELECT (SELECT title FROM task WHERE id = ?1 AND state = 'active' AND holder = ?2)";
const BEGAN: &str = "SELECT coalesce(
    (SELECT min(at) FROM task_step WHERE session = ?1 AND agent = ?2 AND action = 'take'),
    (SELECT s.at FROM task AS t JOIN task_step AS s ON s.id = t.step WHERE t.id = ?3))";
const WRITTEN: &str = "SELECT EXISTS (SELECT 1 FROM task_note WHERE task = ?1 AND author = ?2 AND created_at >= ?3)
    OR EXISTS (SELECT 1 FROM memory WHERE task = ?1 AND owner = ?2 AND created_at >= ?3 AND instr(title, ?4) <> 1)
    OR EXISTS (SELECT 1 FROM task_step WHERE task = ?1 AND agent = ?2 AND action = 'close' AND at >= ?3)";
const KEPT: &str =
    "SELECT EXISTS (SELECT 1 FROM memory WHERE owner = ?1 AND title = ?2 AND body = ?3
    AND state = 'current' AND task IS NOT NULL)";

fn task_left(
    store: &Store,
    agent: &str,
    session: &str,
    task: &str,
) -> Result<Option<(String, String, String)>, String> {
    let conn = store.connection();
    let title: Option<String> = conn
        .query_row(HELD, [task, agent], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let Some(title) = title else {
        return Ok(None);
    };
    let began: Option<String> = conn
        .query_row(BEGAN, [session, agent, task], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let Some(began) = began else {
        return Ok(None);
    };
    let prefix = nucleus_memory::AGREEMENT_TITLE;
    let written: bool = conn
        .query_row(WRITTEN, [task, agent, began.as_str(), prefix], |row| {
            row.get(0)
        })
        .map_err(|error| error.to_string())?;
    Ok((!written).then_some((task.to_owned(), title, began)))
}

fn look(home: &Path, agent: &str, session: &str, notes: &Notes) -> Result<Looked, String> {
    let store = Store::open(home).map_err(|error| error.to_string())?;
    let writes = store.agent(agent).map_err(|error| error.to_string())?.kind != AgentKind::Worker;
    let task = match &notes.rung {
        Some(rung) => task_left(&store, agent, session, &rung.task)?,
        None => None,
    };
    let mut kept = Vec::new();
    for line in notes
        .lines
        .iter()
        .filter(|line| line.kind == Kind::Agreement)
    {
        let title = nucleus_memory::title(session, &line.key);
        let found: bool = store
            .connection()
            .query_row(KEPT, [agent, title.as_str(), line.text.as_str()], |row| {
                row.get(0)
            })
            .map_err(|error| error.to_string())?;
        if found {
            kept.push(line.key.clone());
        }
    }
    Ok(Looked { task, kept, writes })
}

fn pending(number: usize, line: &Line) -> String {
    let key = escape_line(&line.key);
    let from = line
        .from
        .as_ref()
        .map_or_else(String::new, |who| format!(", from {}", escape_line(who)));
    let text = escape_line(&line.text);
    format!(
        "{number}. pending {key}{from}: {text}\n   make it a task: kioku open --why {} -- {}\n   then, or to let it go: kioku session drop {key}\n",
        quoted(OPEN_WHY),
        quoted(&text)
    )
}

fn task(number: usize, (id, title, began): &(String, String, String)) -> String {
    let id = escape_line(id);
    let since = began.get(..16).unwrap_or(began).replace('T', " ");
    format!(
        "{number}. task {id} | {} | taken by this session with nothing written on it since {since} UTC\n   say where it stands: kioku note {id} {WHERE}\n   or leave it: kioku park {id} --note {WHERE}\n",
        escape_line(title)
    )
}

fn told(notes: &Notes, looked: &Result<Looked, String>) -> String {
    let mut lines = String::new();
    if let Err(why) = looked {
        writeln!(lines, "- the memory did not answer, so the task of the session and the agreements were not looked at: {}", escape_line(why)).ok();
    }
    for line in notes
        .lines
        .iter()
        .filter(|line| line.kind == Kind::Agreement)
    {
        let (kept, writes) = looked.as_ref().map_or((true, false), |looked| {
            (looked.kept.contains(&line.key), looked.writes)
        });
        if kept {
            continue;
        }
        let (key, text) = (escape_line(&line.key), escape_line(&line.text));
        writeln!(lines, "- agreement {key} dies with the session: {text}").ok();
        if writes {
            writeln!(
                lines,
                "  to keep it in the task the session takes: kioku session agree {key} {}",
                quoted(&text)
            )
            .ok();
        }
    }
    if lines.is_empty() {
        return lines;
    }
    format!("told, it does not stop the close:\n{lines}")
}

/// Closes the session when nothing is open, and says what is open when something is.
///
/// # Errors
/// Returns the stop with status 4 and the list when something is open, and the failures of archiving.
pub(crate) fn run(
    home: &Path,
    folder: &Folder,
    session: &str,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let notes = if folder.live(session).exists() {
        folder.peek(session).unwrap_or_default()
    } else {
        Notes::default()
    };
    let looked = match declared_agent().ok().flatten() {
        Some(agent) if notes.rung.is_some() || !notes.lines.is_empty() => {
            look(home, &agent, session, &notes)
        }
        _ => Ok(Looked {
            task: None,
            kept: Vec::new(),
            writes: false,
        }),
    };
    let mut open: Vec<String> = Vec::new();
    for line in notes.lines.iter().filter(|line| line.kind == Kind::Pending) {
        open.push(pending(open.len().saturating_add(1), line));
    }
    if let Ok(Looked {
        task: Some(held), ..
    }) = &looked
    {
        open.push(task(open.len().saturating_add(1), held));
    }
    let told = told(&notes, &looked);
    if open.is_empty() {
        say(out, &told)?;
        return crate::nucleus_cmds::close(folder, session, out);
    }
    let count = match open.len() {
        1 => "1 thing is open".to_owned(),
        many => format!("{many} things are open"),
    };
    Err(Failure::answer(
        ASKED,
        format!(
            "session {session} | not archived: {count}\n{}{told}then run kioku session close again",
            open.concat()
        ),
    ))
}
