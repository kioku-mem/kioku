//! Which drawer a path belongs to, for the close of a turn: the deepest drawer whose folder holds it, seen by whoever
//! calls or not, compared in both the clean and the resolved form of the path.

use crate::terminal_reader::clean;
use kioku_core::{AgentInfo, Store};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A folder that belongs to a drawer: its root or a folder it was given besides.
struct Root {
    drawer: String,
    folder: String,
    clean: PathBuf,
    resolved: PathBuf,
    seen: bool,
}

/// The folders of every drawer that has one.
pub(crate) struct Roots {
    roots: Vec<Root>,
}

/// Where a path falls.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Place {
    /// The id of the drawer.
    pub(crate) drawer: String,
    /// The folder of the drawer that holds the path, as the drawer has it, relative to the house.
    pub(crate) folder: String,
    /// The path inside that folder, with `/` between its parts; empty for the folder itself.
    pub(crate) inside: String,
    /// The path with its links resolved, which tells two names of one file apart from two files.
    pub(crate) identity: PathBuf,
    /// The last part of the path as it was written.
    pub(crate) name: String,
}

/// The path with the links of what exists resolved: the folder nearest above it that exists is resolved, and what is
/// below it is kept as it is.
fn resolve(path: &Path) -> PathBuf {
    let mut rest: Vec<OsString> = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        if let Ok(real) = std::fs::canonicalize(&current) {
            return rest.iter().rev().fold(real, |mut out, part| {
                out.push(part);
                out
            });
        }
        let Some(name) = current.file_name().map(OsString::from) else {
            return path.to_path_buf();
        };
        rest.push(name);
        if !current.pop() {
            return path.to_path_buf();
        }
    }
}

impl Roots {
    /// Reads every drawer with a folder, and which of them `agent` sees.
    ///
    /// # Errors
    /// Returns the error of the database when it cannot be read.
    pub(crate) fn load(store: &Store, agent: &AgentInfo) -> Result<Self, kioku_core::Error> {
        let seen =
            |drawer: &str| agent.drawers.is_empty() || agent.drawers.iter().any(|d| d == drawer);
        let mut found: Vec<(String, String)> = Vec::new();
        for drawer in store.drawers()? {
            if let Some(path) = drawer.path {
                found.push((drawer.id, path));
            }
        }
        for folder in store.folders(None)? {
            found.push((folder.drawer, folder.path));
        }
        let roots = found
            .into_iter()
            .map(|(drawer, folder)| {
                let clean = clean(&store.home().join(&folder));
                Root {
                    seen: seen(&drawer),
                    resolved: resolve(&clean),
                    drawer,
                    folder,
                    clean,
                }
            })
            .collect();
        Ok(Self { roots })
    }

    /// The place of a path: the deepest root that holds it in any of the four ways (the path clean or resolved, the
    /// root clean or resolved). `None` when no root holds it, and when the deepest belongs to a drawer that the caller
    /// does not see: that path is nobody's.
    pub(crate) fn place(&self, path: &Path) -> Option<Place> {
        let clean_path = clean(path);
        let resolved = resolve(&clean_path);
        let mut best: Option<(usize, &Root, PathBuf)> = None;
        for root in &self.roots {
            let pairs = [
                (&resolved, &root.resolved),
                (&clean_path, &root.clean),
                (&resolved, &root.clean),
                (&clean_path, &root.resolved),
            ];
            let found = pairs.iter().find_map(|(file, folder)| {
                let inside = file.strip_prefix(folder).ok()?;
                Some((folder.components().count(), inside.to_path_buf()))
            });
            if let Some((depth, inside)) = found
                && best.as_ref().is_none_or(|(deepest, _, _)| depth > *deepest)
            {
                best = Some((depth, root, inside));
            }
        }
        let (_, root, inside) = best?;
        root.seen.then(|| Place {
            drawer: root.drawer.clone(),
            folder: root.folder.clone(),
            inside: inside
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/"),
            identity: resolved,
            name: clean_path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        })
    }
}
