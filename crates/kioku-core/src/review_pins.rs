//! The pinned memories whose paper does not hold them. The paper of a memory is the one of its newest pin. A paper is
//! a path read from the folder of the house, exactly as it is written: a path that leaves the house is never opened,
//! and a symbolic link inside the house is inside, wherever it points.

use crate::error::Result;
use crate::render::escape_line;
use crate::review::{Asked, ordered};
use rusqlite::Connection;
use std::io::Read;
use std::path::{Component, Path};

/// How many bytes of a paper are read to look for a number.
const PAPER_BYTES: u64 = 1_000_000;

/// A pinned memory: its number, its state, its drawer and the paper of its newest pin.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PinRow {
    pub id: i64,
    pub state: String,
    pub drawer: String,
    pub paper: String,
}

/// The pinned memories of a drawer, the lowest number first.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn rows(conn: &Connection, drawer: &str) -> Result<Vec<PinRow>> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.state, m.drawer, p.paper FROM memory AS m \
         JOIN pin AS p ON p.memory = m.id AND p.id = (SELECT max(q.id) FROM pin AS q WHERE q.memory = m.id) \
         WHERE m.drawer = ?1 ORDER BY m.id",
    )?;
    let found = statement
        .query_map([drawer], |row| {
            Ok(PinRow {
                id: row.get(0)?,
                state: row.get(1)?,
                drawer: row.get(2)?,
                paper: row.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(found)
}

/// Whether a paper is written as a path: it has a `/` or ends in `.md` or `.txt`.
fn is_path(paper: &str) -> bool {
    paper.contains('/') || paper.as_bytes().ends_with(b".md") || paper.as_bytes().ends_with(b".txt")
}

/// The path of a paper inside the house, with its `.` and `..` worked out as written, or `None` when it is absolute
/// or a `..` takes it out of the house.
fn inside(paper: &str) -> Option<String> {
    if matches!(
        Path::new(paper).components().next(),
        Some(Component::Prefix(_) | Component::RootDir)
    ) {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in paper.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Whether the text cites the memory: `#` and its number, whole.
fn cites(text: &str, number: i64) -> bool {
    let wanted = number.to_string();
    text.match_indices('#').any(|(at, _)| {
        let rest = text.get(at.saturating_add(1)..).unwrap_or_default();
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let after = rest
            .get(digits.len()..)
            .and_then(|tail| tail.chars().next());
        digits == wanted && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

/// What is wrong with the paper of a memory that is current, as the end of its line, or `None` when it holds it.
fn problem(house: &Path, row: &PinRow) -> Option<String> {
    let number = row.id;
    if !is_path(&row.paper) {
        return Some(format!(
            "which is not a path | fix: kioku pin {number} <path from the house>"
        ));
    }
    let Some(relative) = inside(&row.paper) else {
        return Some(format!(
            "which is outside the house | fix: kioku pin {number} <path inside the house>"
        ));
    };
    let path = house.join(relative);
    let missing = format!(
        "which is not in the house | fix: kioku pin {number} <new path>, or write the rule in its paper"
    );
    match std::fs::metadata(&path) {
        Ok(found) if found.is_file() => {}
        Ok(_) => return Some(missing),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Some(missing);
        }
        Err(_) => return Some("which cannot be read | fix: check its permissions".to_owned()),
    }
    let mut bytes = Vec::new();
    let read =
        std::fs::File::open(&path).and_then(|file| file.take(PAPER_BYTES).read_to_end(&mut bytes));
    if read.is_err() {
        return Some("which cannot be read | fix: check its permissions".to_owned());
    }
    (!cites(&String::from_utf8_lossy(&bytes), number)).then(|| {
        format!("but the paper does not cite #{number} | fix: put #{number} on the line of the rule in the paper")
    })
}

/// The line of a pinned memory, or `None` when its paper holds it or it was replaced.
fn line(house: &Path, row: &PinRow) -> Option<String> {
    let paper = escape_line(&row.paper);
    match row.state.as_str() {
        "superseded" => None,
        "archived" => Some(format!(
            "#{} is archived and lives in {paper} | fix: confirm it with its owner; an archived memory is not pinned again",
            row.id
        )),
        _ => {
            let wrong = problem(house, row)?;
            Some(format!("#{} lives in {paper}, {wrong}", row.id))
        }
    }
}

/// The lines of the pinned memories that do not fit, by number.
pub(crate) fn cases(asked: &Asked<'_>, house: &Path, pins: &[PinRow]) -> Vec<String> {
    ordered(
        pins.iter()
            .filter_map(|row| {
                let text = line(house, row)?;
                Some((row.id, format!("{text}{}", asked.tail(&row.drawer))))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paper_is_a_path_when_it_has_a_slash_or_ends_in_md_or_txt() {
        for paper in ["docs/rules", "METODO.md", "rules.txt", "a/b.md"] {
            assert!(is_path(paper), "{paper}");
        }
        for paper in ["the person", "METODO", "rules.md.bak", ""] {
            assert!(!is_path(paper), "{paper}");
        }
    }

    #[test]
    fn a_path_is_inside_the_house_unless_it_is_absolute_or_a_dotdot_takes_it_out() {
        assert_eq!(inside("a/b.md").as_deref(), Some("a/b.md"));
        assert_eq!(inside("./a//b.md").as_deref(), Some("a/b.md"));
        assert_eq!(inside("a/../b.md").as_deref(), Some("b.md"));
        assert_eq!(inside("../b.md"), None);
        assert_eq!(inside("a/../../b.md"), None);
        assert_eq!(inside("/etc/b.md"), None);
    }

    #[test]
    fn a_number_is_cited_when_it_stands_whole_after_a_hash() {
        assert!(cites("- rule (#12).", 12));
        assert!(cites("#12", 12));
        assert!(cites("x #1 y #12", 12));
        assert!(!cites("#123", 12));
        assert!(!cites("#12", 1));
        assert!(!cites("#12a", 12));
        assert!(!cites("12", 12));
        assert!(!cites("", 12));
    }
}
