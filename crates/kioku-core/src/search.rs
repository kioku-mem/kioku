//! Searching memories by words with the full-text index.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::hops::{self, Hop};
use crate::search_jots::{self, JotHit};
use crate::search_personal;

/// How many memories a search shows when the caller does not say.
pub const DEFAULT_LIMIT: usize = 5;
/// The most memories a search may show.
pub const MAX_LIMIT: usize = 1_000;
/// The most distinct words one search looks for; the rest are left out.
pub const MAX_TERMS: usize = 32;
/// The most letters of one word; the rest of a longer word is left out.
pub const MAX_TERM_LETTERS: usize = 100;
/// How many letters of a body are read from the database for a search; the answer shows fewer.
pub const BODY_LETTERS: usize = 600;

/// Where a search looks.
#[derive(Clone, Copy, Debug)]
pub enum Scope<'a> {
    /// The drawer of the folder the caller is in: the path relative to the house, or `None` outside of it.
    Here(Option<&'a str>),
    /// The drawer asked for by id or alias.
    Drawer(&'a str),
    /// Every drawer but the personal one and the internal one.
    All,
}

/// A search to run.
#[derive(Clone, Copy, Debug)]
pub struct Search<'a> {
    /// The words to look for, as `terms` returns them.
    pub terms: &'a [String],
    /// Where to look.
    pub scope: Scope<'a>,
    /// How many memories to return at most.
    pub limit: usize,
}

/// What a search looked in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Searched {
    /// One drawer; `by_default` is true when the caller did not ask for it.
    Drawer {
        /// The id of the drawer.
        id: String,
        /// Whether it came from the folder the caller is in.
        by_default: bool,
    },
    /// Every drawer but the personal one and the internal one.
    Everywhere,
}

/// A memory found by a search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hit {
    /// The number of the memory.
    pub id: i64,
    /// The type.
    pub kind: String,
    /// The id of the drawer.
    pub drawer: String,
    /// The agent that owns the memory.
    pub owner: String,
    /// `current`, `superseded` or `archived`.
    pub state: String,
    /// When it was saved, in UTC.
    pub created_at: String,
    /// The title, as written.
    pub title: String,
    /// The start of the body, as written.
    pub body: String,
    /// Whether the body goes on after `body`.
    pub body_goes_on: bool,
    /// What lies one hop away, at most five.
    pub hops: Vec<Hop>,
    /// How many more hops there are than `hops` holds.
    pub more_hops: usize,
    /// For a replaced memory, the memory that counts today.
    pub valid_today: Option<i64>,
    /// The id of the task the memory lives in, if it does.
    pub task: Option<String>,
}

/// The answer to a search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Found {
    /// Where it looked.
    pub searched: Searched,
    /// The memories, best first, at most the limit.
    pub hits: Vec<Hit>,
    /// How many more memories match than are in `hits`.
    pub more: usize,
    /// The unverified jots that match, apart from the memories, at most the limit.
    pub jots: Vec<JotHit>,
    /// How many more jots match than are in `jots`.
    pub more_jots: usize,
    /// When nothing was found: how many memories and unverified jots of the personal drawer match, if the caller
    /// may read them and did not ask for that drawer; 0 otherwise.
    pub personal: usize,
}

fn is_word_letter(c: char) -> bool {
    c.is_alphanumeric() || ('\u{300}'..='\u{36f}').contains(&c)
}

/// The words to look for in what a person typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Terms {
    /// The words, in the order they were typed.
    pub words: Vec<String>,
    /// Whether some word, or part of a word, was left out because of the limits.
    pub cut: bool,
}

/// The words to look for in what a person typed. A word is a run of letters and digits; everything else
/// separates words, so the text can never act as the syntax of the index. A word that repeats is left out.
#[must_use]
pub fn terms(typed: &[String]) -> Terms {
    let mut words: Vec<String> = Vec::new();
    let mut cut = false;
    for text in typed {
        for piece in text.split(|c| !is_word_letter(c)) {
            if !piece.chars().any(char::is_alphanumeric) {
                continue;
            }
            cut |= piece.chars().nth(MAX_TERM_LETTERS).is_some();
            let word: String = piece
                .chars()
                .take(MAX_TERM_LETTERS)
                .collect::<String>()
                .to_lowercase();
            if words.contains(&word) {
                continue;
            }
            if words.len() < MAX_TERMS {
                words.push(word);
            } else {
                cut = true;
            }
        }
    }
    Terms { words, cut }
}

/// The expression the index understands for these words: each word is a quoted string and they are joined with
/// OR. The words hold only letters and digits, so nothing in them can be taken for syntax.
fn expression(words: &[String]) -> String {
    words
        .iter()
        .map(|word| format!("\"{word}\""))
        .collect::<Vec<_>>()
        .join(" OR ")
}

/// Reads a search hit from a row of ten columns: number, type, drawer, owner, state, date, title, the start of
/// the body, whether the body goes on, and the task.
pub(crate) fn hit_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Hit> {
    Ok(Hit {
        id: row.get(0)?,
        kind: row.get(1)?,
        drawer: row.get(2)?,
        owner: row.get(3)?,
        state: row.get(4)?,
        created_at: row.get(5)?,
        title: row.get(6)?,
        body: row.get(7)?,
        body_goes_on: row.get(8)?,
        task: row.get(9)?,
        hops: Vec::new(),
        more_hops: 0,
        valid_today: None,
    })
}

fn may_see(agent: &AgentInfo, drawer: &str) -> bool {
    agent.drawers.is_empty() || agent.drawers.iter().any(|tied| tied == drawer)
}

macro_rules! matching {
    () => {
        "FROM memory_fts JOIN memory AS m ON m.id = memory_fts.rowid \
         WHERE memory_fts MATCH ?1 \
         AND (CASE ?2 WHEN 1 THEN m.drawer = ?3 \
              ELSE m.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) END) \
         AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?4) \
              OR m.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?4))"
    };
}

impl Store {
    pub(crate) fn search_target(&self, agent: &AgentInfo, scope: Scope<'_>) -> Result<Searched> {
        match scope {
            Scope::All => Ok(Searched::Everywhere),
            Scope::Drawer(token) => {
                let id = drawer::resolve(&self.conn, token)?;
                if !may_see(agent, &id) {
                    return Err(drawer::unknown(token));
                }
                Ok(Searched::Drawer {
                    id,
                    by_default: false,
                })
            }
            Scope::Here(path) => {
                let id = path
                    .map(|path| drawer::by_path(&self.conn, path))
                    .transpose()?
                    .flatten()
                    .ok_or_else(|| {
                        Error::Refused(
                            "cannot tell which drawer this folder belongs to; pass --drawer <id> to search one drawer or --all to search every drawer"
                                .to_owned(),
                        )
                    })?;
                if !may_see(agent, &id) {
                    return Err(Error::Refused(format!(
                        "agent '{}' is tied to other drawers and cannot search here; pass --drawer <id>",
                        agent.name
                    )));
                }
                Ok(Searched::Drawer {
                    id,
                    by_default: true,
                })
            }
        }
    }

    /// Searches the memories for `caller`. Every registered agent reads what everyone saved, except an agent
    /// tied to some drawers, who does not see the others. The current memories come first; then the best
    /// match, with the title weighing three times the body; then the newest.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the drawer cannot be used.
    pub fn search(&self, caller: &str, request: &Search<'_>) -> Result<Found> {
        let agent = self.agent(caller)?;
        let searched = self.search_target(&agent, request.scope)?;
        let (one, drawer_id) = match &searched {
            Searched::Drawer { id, .. } => (1_i64, id.as_str()),
            Searched::Everywhere => (0_i64, ""),
        };
        let expression = expression(request.terms);
        let limit = i64::try_from(request.limit).unwrap_or(i64::MAX);
        let letters = i64::try_from(BODY_LETTERS).unwrap_or(i64::MAX);
        let mut statement = self.conn.prepare(concat!(
            "SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, \
             substr(m.body, 1, ?6), length(m.body) > ?6, m.task ",
            matching!(),
            " ORDER BY (m.state <> 'current'), bm25(memory_fts, 3.0, 1.0), m.id DESC LIMIT ?5"
        ))?;
        let mut hits = statement
            .query_map(
                (&expression, one, drawer_id, &agent.name, limit, letters),
                hit_from_row,
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let total: i64 = self.conn.query_row(
            concat!("SELECT count(*) ", matching!()),
            (&expression, one, drawer_id, &agent.name),
            |row| row.get(0),
        )?;
        hops::attach(&self.conn, &agent, &mut hits)?;
        let shown = i64::try_from(hits.len()).unwrap_or(i64::MAX);
        let more = usize::try_from(total.saturating_sub(shown)).unwrap_or(0);
        let (jots, more_jots) =
            search_jots::find(&self.conn, &agent, &searched, &expression, limit)?;
        let personal = if hits.is_empty() && jots.is_empty() {
            search_personal::count(&self.conn, &agent, &searched, &expression)?
        } else {
            0
        };
        Ok(Found {
            searched,
            hits,
            more,
            jots,
            more_jots,
            personal,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(typed: &[&str]) -> Vec<String> {
        terms(
            &typed
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>(),
        )
        .words
    }

    #[test]
    fn a_word_is_a_run_of_letters_and_digits() {
        assert_eq!(words(&["printer", "Setup"]), ["printer", "setup"]);
        assert_eq!(
            words(&["col:printer", "-a_b"]),
            ["col", "printer", "a", "b"]
        );
        assert_eq!(
            words(&["camion", "d\u{e9}j\u{e0}"]),
            ["camion", "d\u{e9}j\u{e0}"]
        );
    }

    #[test]
    fn syntax_and_signs_are_never_words() {
        for typed in [
            "((", "'", "\"", "*", "^", "-", "", "  ", "\u{1b}", "..", "\\", "%",
        ] {
            assert!(words(&[typed]).is_empty(), "{typed:?}");
        }
        assert_eq!(words(&["NEAR(a b)"]), ["near", "a", "b"]);
        assert_eq!(words(&["a\"b"]), ["a", "b"]);
    }

    #[test]
    fn repeated_words_count_once_and_there_is_a_ceiling() {
        assert_eq!(words(&["Cat", "cat", "CAT dog"]), ["cat", "dog"]);
        let many: Vec<String> = (0..100).map(|n| format!("w{n}")).collect();
        let limited = terms(&many);
        assert_eq!(limited.words.len(), MAX_TERMS);
        assert!(limited.cut);
        let long = "x".repeat(500);
        assert_eq!(words(&[&long])[0].chars().count(), MAX_TERM_LETTERS);
        assert!(terms(&[long]).cut);
        assert!(!terms(&["short words only".to_owned()]).cut);
    }

    #[test]
    fn the_expression_quotes_every_word_and_joins_them_with_or() {
        let both = words(&["printer", "setup"]);
        assert_eq!(expression(&both), "\"printer\" OR \"setup\"");
    }
}
