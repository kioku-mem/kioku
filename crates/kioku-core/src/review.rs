//! The review without a model: what does not fit in the memory of a drawer, listed and never changed. Duplicates by
//! groups, typos, ids and numbers that are cited and do not exist, and pinned memories whose paper does not hold them.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::corpus::{self, MemoryRow};
use crate::error::Result;
use crate::language::{self, Language};
use crate::look;
use crate::review_cites;
use crate::review_groups;
use crate::review_pins::{self, PinRow};
use crate::review_typos;
use crate::search::Scope;
use rusqlite::Connection;

/// One kind of thing that does not fit, with every case it found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Section {
    /// The name that heads the section.
    pub name: &'static str,
    /// One line for each case, in the order they are told, without indent.
    pub cases: Vec<String>,
    /// The line that says how to put the cases right, when the section has one.
    pub hint: Option<&'static str>,
}

/// What a review found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reviewed {
    /// The drawer that was looked at, or `None` for every drawer.
    pub drawer: Option<String>,
    /// The language of the house when the review ran.
    pub language: Language,
    /// The sections that have something, in their order.
    pub sections: Vec<Section>,
}

/// What a review needs to know about who asks and where.
pub(crate) struct Asked<'a> {
    /// The agent that asks.
    pub caller: &'a str,
    /// The language of the house.
    pub language: Language,
    /// Whether every drawer is looked at: each line then says its drawer.
    pub every: bool,
}

impl Asked<'_> {
    /// What ends the line of a case: the drawer, when every drawer is looked at.
    pub(crate) fn tail(&self, drawer: &str) -> String {
        if self.every {
            format!(" | drawer {drawer}")
        } else {
            String::new()
        }
    }
}

/// The way to correct a memory: the owner replaces it; another agent adopts it first and replaces the copy.
pub(crate) fn fix_memory(owner: &str, caller: &str, number: i64) -> String {
    if owner == caller {
        format!("kioku supersede {number} --reason <why> -- <title> <text>")
    } else {
        format!(
            "kioku adopt {number}, then replace your copy: kioku supersede <copy> --reason <why> -- <title> <text>"
        )
    }
}

/// The cases of each drawer, ordered once for all of them.
pub(crate) fn ordered<K: Ord>(mut found: Vec<(K, String)>) -> Vec<String> {
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().map(|(_, line)| line).collect()
}

/// What the database says, read inside one read-only transaction.
struct Gathered {
    label: Option<String>,
    language: Language,
    groups: Vec<String>,
    typos: Vec<String>,
    cites: Vec<String>,
    pins: Vec<PinRow>,
}

fn gather(conn: &Connection, agent: &AgentInfo, scope: Scope<'_>) -> Result<Gathered> {
    let language = language::current(conn)?;
    let drawers = look::drawers(conn, agent, scope)?;
    let asked = Asked {
        caller: &agent.name,
        language,
        every: drawers.label.is_none(),
    };
    let mut memories: Vec<(String, Vec<MemoryRow>)> = Vec::new();
    for id in &drawers.ids {
        memories.push((id.clone(), corpus::current_memories(conn, id)?));
    }
    let mut pins = Vec::new();
    for id in &drawers.ids {
        pins.extend(review_pins::rows(conn, id)?);
    }
    Ok(Gathered {
        groups: review_groups::cases(&asked, &memories),
        typos: review_typos::cases(&asked, &memories),
        cites: review_cites::cases(conn, &asked, &drawers.ids, &memories)?,
        label: drawers.label,
        language,
        pins,
    })
}

const MERGE_HINT: &str = "if they say the same, merge them: kioku supersede <one> --merge <other> --reason <why> -- <title> <text>; if one is of another agent, adopt it first (kioku adopt <n>) and merge your copy";

fn section(name: &'static str, cases: Vec<String>, hint: Option<&'static str>) -> Option<Section> {
    (!cases.is_empty()).then_some(Section { name, cases, hint })
}

impl Store {
    /// Reviews the memory of the drawers in `scope` as `caller`: what does not fit is listed and nothing is changed.
    /// The papers of the pinned memories are read from the folder of the house, never from outside it.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, the language of the house is a word this program does
    /// not know, or the drawer cannot be used.
    pub fn review(&mut self, caller: &str, scope: Scope<'_>) -> Result<Reviewed> {
        let agent = self.agent(caller)?;
        let gathered = self.read_only(|conn| gather(conn, &agent, scope))?;
        let asked = Asked {
            caller,
            language: gathered.language,
            every: gathered.label.is_none(),
        };
        let pinned = review_pins::cases(&asked, self.home(), &gathered.pins);
        let sections = [
            section("duplicates", gathered.groups, Some(MERGE_HINT)),
            section("typos", gathered.typos, None),
            section("ids and numbers that do not exist", gathered.cites, None),
            section("pinned", pinned, None),
        ];
        Ok(Reviewed {
            drawer: gathered.label,
            language: gathered.language,
            sections: sections.into_iter().flatten().collect(),
        })
    }
}
