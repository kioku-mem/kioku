//! The things of the map that a text names: the names and the aliases of the live things that the viewer sees in some drawers,
//! found as whole words in the plain form of the text (rule N2). A name that several of those things share is left out. It is
//! worked out when it is read: nothing here makes a thing or writes a mention.

use crate::error::Result;
use crate::map_find::{aliases_seen, drawer_class};
use crate::map_plain::plain;
use crate::map_reach::{DrawerPlace, MapRow, MapViewer, map_reach};
use rusqlite::Connection;

/// The fewest letters of a name or an alias that is looked for in a text.
pub(crate) const FEWEST_LETTERS: usize = 4;

/// A thing that a text names.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextThing {
    /// The number of the thing.
    pub id: i64,
    /// Its name as it is stored.
    pub name: String,
    /// Its kind, when it has one.
    pub kind: Option<String>,
    /// Its drawer.
    pub drawer: String,
}

/// A name in a text that several things share, which is not wired.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedName {
    /// The name, as the first of those things stores it.
    pub name: String,
    /// The things that share it.
    pub things: Vec<TextThing>,
}

/// What a text names.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TextThings {
    /// The things it names, each once, in the order they first come in the text.
    pub named: Vec<TextThing>,
    /// The names it holds that several things share, in the order they first come in the text.
    pub shared: Vec<SharedName>,
    /// The drawers it looked in: the drawer of the memory, then `home` when it is another one.
    pub looked: Vec<String>,
}

/// A plain form that is looked for, and the things that have it as their name or as an alias.
struct Form {
    plain: String,
    by_name: Vec<usize>,
    by_alias: Vec<usize>,
}

/// The forms a catalog keeps when it is narrowed, and the things that have one of them as an alias.
pub(crate) struct Narrow {
    pub(crate) forms: Vec<String>,
    pub(crate) owners: Vec<i64>,
}

/// The things that a viewer sees in some drawers, with the forms they are looked for by.
pub(crate) struct Catalog {
    things: Vec<TextThing>,
    forms: Vec<Form>,
}

impl Catalog {
    fn form(&mut self, plain: String, thing: usize, alias: bool) {
        if plain.chars().count() < FEWEST_LETTERS {
            return;
        }
        let found = self.forms.iter().position(|form| form.plain == plain);
        let at = found.unwrap_or_else(|| {
            self.forms.push(Form {
                plain,
                by_name: Vec::new(),
                by_alias: Vec::new(),
            });
            self.forms.len().saturating_sub(1)
        });
        if let Some(form) = self.forms.get_mut(at) {
            let list = if alias {
                &mut form.by_alias
            } else {
                &mut form.by_name
            };
            if !list.contains(&thing) {
                list.push(thing);
            }
        }
    }

    /// The live things of the drawers that the viewer sees, with their names and the aliases the viewer may know; when
    /// it is narrowed, only the things whose name or some alias is one of its forms, which is all that can share one.
    pub(crate) fn load(
        conn: &Connection,
        viewer: &MapViewer<'_>,
        drawers: &[&str],
        narrow: Option<&Narrow>,
    ) -> Result<Self> {
        let mut catalog = Self {
            things: Vec::new(),
            forms: Vec::new(),
        };
        let mut done: Vec<&str> = Vec::new();
        for drawer in drawers {
            if done.contains(drawer) {
                continue;
            }
            done.push(drawer);
            let Some(class) = drawer_class(conn, drawer)? else {
                continue;
            };
            let place = DrawerPlace { drawer, class };
            if !map_reach(viewer, &MapRow::Thing { place }) {
                continue;
            }
            let mut statement = conn.prepare(
                "SELECT id, name, plain, kind FROM thing WHERE drawer = ?1 AND merged_into IS NULL ORDER BY id",
            )?;
            let rows = statement
                .query_map([drawer], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            for (id, name, own, kind) in rows {
                if narrow.is_some_and(|narrow| {
                    !narrow.forms.contains(&own) && !narrow.owners.contains(&id)
                }) {
                    continue;
                }
                let index = catalog.things.len();
                catalog.things.push(TextThing {
                    id,
                    name,
                    kind,
                    drawer: (*drawer).to_owned(),
                });
                catalog.form(own, index, false);
                for (_, alias) in aliases_seen(conn, viewer, (id, place), None)? {
                    catalog.form(alias, index, true);
                }
            }
        }
        Ok(catalog)
    }

    /// The things that a text names, and the names it holds that several things share.
    pub(crate) fn find(&self, text: &str) -> TextThings {
        let text = plain(text);
        let mut named: Vec<(usize, usize)> = Vec::new();
        let mut shared: Vec<(usize, &Vec<usize>)> = Vec::new();
        for form in &self.forms {
            let Some(at) = first_whole(&text, &form.plain) else {
                continue;
            };
            let chosen = if form.by_name.is_empty() {
                &form.by_alias
            } else {
                &form.by_name
            };
            match chosen.as_slice() {
                [one] => named.push((at, *one)),
                [] => {}
                _ => shared.push((at, chosen)),
            }
        }
        named.sort_unstable();
        let mut found = TextThings::default();
        let mut wired: Vec<usize> = Vec::new();
        for (_, index) in named {
            if !wired.contains(&index)
                && let Some(thing) = self.things.get(index)
            {
                wired.push(index);
                found.named.push(thing.clone());
            }
        }
        shared.sort_unstable_by_key(|(at, _)| *at);
        for (_, indexes) in shared {
            if indexes.iter().all(|index| wired.contains(index)) {
                continue;
            }
            let things: Vec<TextThing> = indexes
                .iter()
                .filter_map(|index| self.things.get(*index).cloned())
                .collect();
            if let Some(first) = things.first() {
                found.shared.push(SharedName {
                    name: first.name.clone(),
                    things,
                });
            }
        }
        found
    }
}

/// Where a form first falls in the text as whole words: what is right before and right after is not a letter or a digit, or
/// is the edge of the text.
fn first_whole(text: &str, form: &str) -> Option<usize> {
    text.match_indices(form).map(|(at, _)| at).find(|at| {
        let before = text.get(..*at).and_then(|head| head.chars().next_back());
        let after = text
            .get(at.saturating_add(form.len())..)
            .and_then(|tail| tail.chars().next());
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// The id of the drawer `home`.
pub(crate) fn home(conn: &Connection) -> Result<String> {
    Ok(
        conn.query_row("SELECT id FROM drawer WHERE class = 'home'", [], |row| {
            row.get(0)
        })?,
    )
}

/// What a text names for a viewer when it is the text of a memory of `drawer` (rule N2): the live things of that drawer and
/// of `home` that the viewer sees, by name or by alias, as whole words of four letters or more. A name that several of them
/// share is left out and said apart. It writes nothing; `looked` says the drawers it looked in.
pub(crate) fn text_names(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    drawer: &str,
    text: &str,
) -> Result<TextThings> {
    let home = home(conn)?;
    let mut found = Catalog::load(conn, viewer, &[drawer, &home], None)?.find(text);
    found.looked.push(drawer.to_owned());
    if home != drawer {
        found.looked.push(home);
    }
    Ok(found)
}
