//! Reading what the texts of many memories name (rule N2) with the catalog of `map_text`: the catalog of each drawer is
//! loaded once, and a reader of some things loads only the things that have one of their forms, so that a thing named
//! in thousands of memories is read at once. It decides nothing of its own: what a text names is what the catalog finds.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::map_reach::{DrawerClass, DrawerPlace, MapViewer};
use crate::map_text::{Catalog, Narrow, TextThing, home};
use rusqlite::Connection;

/// What the texts of many memories name for one caller, with the viewer that `save` uses: the personal drawer is seen
/// for a memory kept in it. A reader made with `only` says of its things what the whole catalog says.
pub(crate) struct TextReader<'a> {
    conn: &'a Connection,
    agent: &'a AgentInfo,
    home: String,
    narrow: Option<Narrow>,
    catalogs: Vec<(String, Catalog)>,
}

impl<'a> TextReader<'a> {
    /// A reader of every thing.
    pub(crate) fn new(conn: &'a Connection, agent: &'a AgentInfo) -> Result<Self> {
        Ok(Self {
            conn,
            agent,
            home: home(conn)?,
            narrow: None,
            catalogs: Vec::new(),
        })
    }

    /// A reader of some things: it keeps their names and every alias, said by anyone, and loads only the things that
    /// have one of those forms. What it says of other things is not to be used.
    pub(crate) fn only(conn: &'a Connection, agent: &'a AgentInfo, things: &[i64]) -> Result<Self> {
        let mut narrow = Narrow {
            forms: Vec::new(),
            owners: Vec::new(),
        };
        let mut forms = conn.prepare(
            "SELECT plain FROM thing WHERE id = ?1 UNION SELECT plain FROM thing_alias WHERE thing = ?1",
        )?;
        for thing in things {
            for form in forms.query_map([thing], |row| row.get::<_, String>(0))? {
                let form = form?;
                if !narrow.forms.contains(&form) {
                    narrow.forms.push(form);
                }
            }
        }
        let mut owners = conn.prepare("SELECT DISTINCT thing FROM thing_alias WHERE plain = ?1")?;
        for form in &narrow.forms {
            for owner in owners.query_map([form], |row| row.get::<_, i64>(0))? {
                narrow.owners.push(owner?);
            }
        }
        Ok(Self {
            narrow: Some(narrow),
            ..Self::new(conn, agent)?
        })
    }

    /// The expression of the index of words that finds every text that may name the things of the reader: each of their
    /// forms as a phrase, joined by OR (a plain form holds no double quote). Empty for a reader with no form.
    pub(crate) fn phrases(&self) -> String {
        let forms = self
            .narrow
            .as_ref()
            .map_or(&[][..], |narrow| narrow.forms.as_slice());
        let quoted: Vec<String> = forms.iter().map(|form| format!("\"{form}\"")).collect();
        quoted.join(" OR ")
    }

    /// The things that the text of a memory kept in `place` names, each once, in the order they first come.
    pub(crate) fn names(&mut self, place: DrawerPlace<'_>, text: &str) -> Result<Vec<TextThing>> {
        if !self
            .catalogs
            .iter()
            .any(|(drawer, _)| drawer == place.drawer)
        {
            let viewer = MapViewer::new(self.agent, place.class == DrawerClass::Personal);
            let drawers = [place.drawer, self.home.as_str()];
            let catalog = Catalog::load(self.conn, &viewer, &drawers, self.narrow.as_ref())?;
            self.catalogs.push((place.drawer.to_owned(), catalog));
        }
        let catalog = self
            .catalogs
            .iter()
            .find(|(drawer, _)| drawer == place.drawer);
        Ok(catalog.map_or_default(|(_, catalog)| catalog.find(text).named))
    }
}
