//! The proof that a task is done: it is read by its form and kept already classified.

use crate::agent::AgentInfo;
use crate::chain::class_of;
use crate::error::{Error, Result};
use crate::render::escape_line;
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

/// The most digits of the number of a memory.
const MOST_DIGITS: usize = 18;
/// The fewest and the most hexadecimal digits of a commit hash.
const HASH_LETTERS: std::ops::RangeInclusive<usize> = 7..=64;

fn not_a_proof(raw: &str) -> Error {
    Error::Usage(format!(
        "'{}' is not a proof; give a commit hash (7 to 64 hexadecimal digits), the number of a memory you can see, or the path of a file that exists, with --proof",
        escape_line(raw)
    ))
}

fn memory_proof(
    conn: &Connection,
    agent: &AgentInfo,
    digits: &str,
    prefixed: bool,
) -> Result<String> {
    if digits.len() > MOST_DIGITS {
        return Err(Error::Usage(format!(
            "a memory number in --proof has at most {MOST_DIGITS} digits; a commit hash has hexadecimal digits"
        )));
    }
    let number: i64 = digits
        .parse()
        .map_err(|_| Error::Usage("the memory number in --proof is not a number".to_owned()))?;
    let drawer: Option<String> = conn
        .query_row("SELECT drawer FROM memory WHERE id = ?1", [number], |row| {
            row.get(0)
        })
        .optional()?;
    // One of the personal drawer is, for who may not read it, as one that is not there.
    let readable = match drawer {
        Some(drawer) => {
            agent.sees(&drawer) && (agent.personal || class_of(conn, &drawer)? != "personal")
        }
        None => false,
    };
    if readable {
        return Ok(format!("memory #{number}"));
    }
    let hint = if !prefixed && digits.len() >= *HASH_LETTERS.start() {
        "digits only are read as a memory number, so if you meant a commit, give a longer hash that includes a letter (a-f) or the full 40-character hash"
    } else {
        "if you meant a commit, give 7 or more hexadecimal digits including a letter (a-f), or the full 40-character hash"
    };
    Err(Error::Refused(format!(
        "there is no memory #{number} that you can see to use as a proof; {hint}"
    )))
}

fn path_proof(raw: &str, dir: &Path) -> Result<String> {
    let full = std::path::absolute(dir.join(raw)).map_err(|_| not_a_proof(raw))?;
    let text = full.to_str().ok_or_else(|| not_a_proof(raw))?;
    if !full.is_file() || text.chars().any(char::is_control) {
        return Err(not_a_proof(raw));
    }
    Ok(format!("path {text}"))
}

/// Reads a proof by its form: a memory number, a commit hash or a file that exists; `dir` is where a relative
/// path starts. The result is `memory #<n>`, `commit <hash>` or `path <absolute path>`.
///
/// # Errors
/// Returns a usage error when the text is not a proof, and a refusal for a memory the agent cannot see.
pub(crate) fn classify(
    conn: &Connection,
    agent: &AgentInfo,
    raw: &str,
    dir: &Path,
) -> Result<String> {
    let raw = raw.trim();
    let (digits, prefixed) = match raw.strip_prefix('#') {
        Some(rest) => (rest, true),
        None => (raw, false),
    };
    if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return memory_proof(conn, agent, digits, prefixed);
    }
    if HASH_LETTERS.contains(&raw.len()) && raw.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(format!("commit {raw}"));
    }
    path_proof(raw, dir)
}
