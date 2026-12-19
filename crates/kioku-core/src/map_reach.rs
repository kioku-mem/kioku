//! Who sees which rows of the map. The map has no rules of access of its own: a row is seen when the drawer and the memory
//! it comes from are seen, with the rules that `search`, `show` and `brief` already have for the drawers. Every command that
//! shows or counts rows of the map asks this one function, so that none of them skips the personal drawer, and what a
//! command counts is counted after the rows are filtered, never on the whole database.

use crate::agent::AgentInfo;

/// What a drawer is, as the column `class` of the table `drawer` says it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawerClass {
    /// The drawer of what is common to the whole house.
    Home,
    /// The drawer of a repository.
    Repo,
    /// The personal drawer: it never comes out with what is common.
    Personal,
    /// The internal drawer: it carries nothing of the map.
    System,
}

impl DrawerClass {
    /// The class that a stored word names, or `None` if it names none.
    #[must_use]
    pub fn from_stored(word: &str) -> Option<Self> {
        match word {
            "home" => Some(Self::Home),
            "repo" => Some(Self::Repo),
            "personal" => Some(Self::Personal),
            "system" => Some(Self::System),
            _ => None,
        }
    }
}

/// The drawer a thing lives in or a memory is kept in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrawerPlace<'a> {
    /// The id of the drawer.
    pub drawer: &'a str,
    /// Its class.
    pub class: DrawerClass,
}

/// One row of the map, with the places that decide whether it is seen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapRow<'a> {
    /// A thing.
    Thing {
        /// Where it lives.
        place: DrawerPlace<'a>,
    },
    /// An alias of a thing.
    Alias {
        /// Where the thing lives.
        thing: DrawerPlace<'a>,
        /// Where the memory that gave the alias is kept; `None` for an alias that the owner wrote without a memory.
        memory: Option<DrawerPlace<'a>>,
    },
    /// A cable.
    Cable {
        /// Where the thing it leaves from lives.
        from: DrawerPlace<'a>,
        /// Where the thing it goes to lives.
        to: DrawerPlace<'a>,
        /// Where the memory it comes from is kept; `None` for a cable of a paper, which has no memory.
        memory: Option<DrawerPlace<'a>>,
    },
    /// A mention of a thing in a memory.
    Mention {
        /// Where the memory is kept.
        memory: DrawerPlace<'a>,
        /// Where the thing lives.
        thing: DrawerPlace<'a>,
    },
}

/// Who is looking and what it asked for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapViewer<'a> {
    /// The drawers the agent is tied to; empty means that it is not tied.
    pub tied: &'a [String],
    /// Whether the personal drawer was asked for: with `--drawer personal`, or by naming a personal thing. `--all` never asks
    /// for it.
    pub asked_personal: bool,
}

impl<'a> MapViewer<'a> {
    /// The viewer that an agent is, a worker included: a worker reads the map as any agent does.
    #[must_use]
    pub fn new(agent: &'a AgentInfo, asked_personal: bool) -> Self {
        Self {
            tied: &agent.drawers,
            asked_personal: asked_personal && agent.personal,
        }
    }

    /// Whether the drawer is seen: the internal one never; the personal one only when it was asked for; and, for an agent
    /// that is tied, only the drawers of its list, `home` and `personal` included.
    #[must_use]
    pub fn sees(&self, place: DrawerPlace<'_>) -> bool {
        let tied_to_it = self.tied.is_empty() || self.tied.iter().any(|tied| tied == place.drawer);
        tied_to_it
            && match place.class {
                DrawerClass::System => false,
                DrawerClass::Personal => self.asked_personal,
                DrawerClass::Home | DrawerClass::Repo => true,
            }
    }

    fn sees_memory(&self, memory: Option<DrawerPlace<'_>>) -> bool {
        memory.is_none_or(|place| self.sees(place))
    }
}

/// Whether the viewer sees the row.
///
/// - A thing is seen when its drawer is.
/// - An alias is seen when its thing is and its memory is; one that a personal memory gave is shown only on a personal
///   thing. The database already refuses an alias of a personal memory on a thing that is not personal, so this rule
///   keeps the answer right for a row that came by another way.
/// - A cable is seen when its two things and its memory are; a cable of a paper has no memory to ask for.
/// - A mention is seen when its memory and its thing are.
#[must_use]
pub fn map_reach(viewer: &MapViewer<'_>, row: &MapRow<'_>) -> bool {
    match *row {
        MapRow::Thing { place } => viewer.sees(place),
        MapRow::Alias { thing, memory } => {
            let from_personal = memory.is_some_and(|place| place.class == DrawerClass::Personal);
            viewer.sees(thing)
                && viewer.sees_memory(memory)
                && (!from_personal || thing.class == DrawerClass::Personal)
        }
        MapRow::Cable { from, to, memory } => {
            viewer.sees(from) && viewer.sees(to) && viewer.sees_memory(memory)
        }
        MapRow::Mention { memory, thing } => viewer.sees(memory) && viewer.sees(thing),
    }
}

/// How many of the rows the viewer sees, counted after the filter of `map_reach`.
#[must_use]
pub fn map_reach_count<'r, 'a: 'r>(
    viewer: &MapViewer<'_>,
    rows: impl IntoIterator<Item = &'r MapRow<'a>>,
) -> usize {
    rows.into_iter()
        .filter(|row| map_reach(viewer, row))
        .count()
}
