//! The commands of the notes of a session: `kioku session ...`. They work on a file of the house, never on the
//! database, so they work with the database down; only noting an agreement then also tries the memory.

use crate::failure::Failure;
use crate::notes::say;
use crate::nucleus::{Kind, Line, MOST_LINES, Notes};
use crate::nucleus_disk::{Closed, Folder};
use crate::nucleus_memory;
use crate::session::{locate_home, required_session};
use crate::session_args::SessionCommand;
use kioku_core::render::escape_line;
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

const COMES_BACK: &str = "it comes back if the session is resumed";

fn heading(session: &str, notes: &Notes) -> String {
    let rung = notes
        .rung
        .as_ref()
        .map_or_else(|| "none".to_owned(), |rung| escape_line(&rung.task));
    format!(
        "session {session} | {} of {MOST_LINES} | rung {rung}\n",
        notes.lines.len()
    )
}

fn show(folder: &Folder, session: &str, out: &mut dyn Write) -> Result<(), Failure> {
    let notes = folder.notes(session)?;
    let mut text = heading(session, &notes);
    if notes.lines.is_empty() {
        text.push_str("empty: note how to work with `kioku session agree <key> <text>` and what is left to check with `kioku session pending <key> <text>`\n");
    }
    for line in &notes.lines {
        text.push_str("- ");
        text.push_str(&line.shown());
        text.push('\n');
    }
    say(out, &text)
}

/// What noting a line did: the line it replaced, how many there are and where the session goes.
struct Noted {
    replaced: Option<Line>,
    count: usize,
    rung: Option<String>,
}

fn put(
    home: &Path,
    folder: &Folder,
    session: &str,
    line: Line,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let (kind, key, text) = (line.kind, line.key.clone(), line.text.clone());
    let noted = folder.change(session, |notes| {
        let replaced = notes.put(line)?;
        Ok(Noted {
            replaced,
            count: notes.lines.len(),
            rung: notes.rung.as_ref().map(|rung| rung.task.clone()),
        })
    })?;
    let (verb, label) = (
        if noted.replaced.is_some() {
            "changed"
        } else {
            "noted"
        },
        if kind == Kind::Agreement {
            "agreement"
        } else {
            "pending"
        },
    );
    let mut answer = format!(
        "{verb} {} | {label} | {} of {MOST_LINES} | session {session}\n",
        escape_line(&key),
        noted.count
    );
    if let Some(old) = &noted.replaced {
        writeln!(answer, "was: {}", old.shown()).ok();
    }
    if kind == Kind::Agreement
        && let Some(line) =
            nucleus_memory::line_after(home, session, noted.rung.as_deref(), &key, &text)
    {
        writeln!(answer, "{line}").ok();
    }
    say(out, &answer)
}

fn drop_line(
    folder: &Folder,
    session: &str,
    key: &str,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let (old, count) = folder.change(session, |notes| {
        let old = notes.take_out(key)?;
        Ok((old, notes.lines.len()))
    })?;
    say(
        out,
        &format!(
            "dropped {} | {count} of {MOST_LINES} | session {session}\nwas: {}\n",
            escape_line(key),
            old.shown()
        ),
    )
}

/// Archives the notes of the session and says what happened.
///
/// # Errors
/// Returns the refusal for notes that cannot be read or moved.
pub(crate) fn close(folder: &Folder, session: &str, out: &mut dyn Write) -> Result<(), Failure> {
    let answer = match folder.close(session)? {
        Closed::Archived => format!("session archived | {COMES_BACK}\n"),
        Closed::AlreadyArchived => format!("session already archived | {COMES_BACK}\n"),
        Closed::Empty => "session empty | nothing to archive\n".to_owned(),
        Closed::Damaged(to) => format!(
            "session notes were damaged | moved aside to {} | nothing was archived\n",
            to.display()
        ),
    };
    say(out, &answer)
}

/// Runs a command of the notes of the session.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(command: &SessionCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let session = required_session()?;
    let home = locate_home()?;
    let folder = Folder::of(&home)?;
    match command {
        SessionCommand::Show => show(&folder, &session, out),
        SessionCommand::Agree { key, text } => {
            let line = Line {
                key: key.clone(),
                kind: Kind::Agreement,
                from: None,
                text: text.clone(),
            };
            put(&home, &folder, &session, line, out)
        }
        SessionCommand::Pending { key, text, from } => {
            let line = Line {
                key: key.clone(),
                kind: Kind::Pending,
                from: from.clone(),
                text: text.clone(),
            };
            put(&home, &folder, &session, line, out)
        }
        SessionCommand::Drop { key } => drop_line(&folder, &session, key, out),
        SessionCommand::Close => crate::session_close::run(&home, &folder, &session, out),
    }
}
