//! Direct dependencies from outside the repository, and the paper that records who reviewed each.

use crate::toml::Toml;
use crate::tree::Tree;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const KINDS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

enum Table<'a> {
    /// `[dependencies]` and its kin: every key is a dependency.
    List,
    /// `[dependencies.name]`: the table describes one dependency.
    Single(&'a str),
}

fn table(section: &str) -> Option<Table<'_>> {
    let parts: Vec<&str> = section.split('.').collect();
    let last = *parts.last()?;
    if KINDS.contains(&last) {
        return Some(Table::List);
    }
    let before = parts.iter().rev().nth(1)?;
    KINDS.contains(before).then_some(Table::Single(last))
}

fn points_inside(value: &str) -> bool {
    let squeezed: String = value.split_whitespace().collect();
    squeezed.contains("path=") || squeezed.contains("workspace=true")
}

fn external_in(toml: &Toml) -> Vec<String> {
    let mut local: BTreeMap<String, bool> = BTreeMap::new();
    for entry in toml.entries() {
        let (name, inside) = match table(&entry.section) {
            None => continue,
            Some(Table::List) => match entry.key.split_once('.') {
                Some((name, rest)) => (name.to_owned(), rest == "workspace" || rest == "path"),
                None => (entry.key.clone(), points_inside(&entry.value)),
            },
            Some(Table::Single(name)) => (
                name.to_owned(),
                entry.key == "path" || entry.key == "workspace",
            ),
        };
        let slot = local.entry(name).or_insert(false);
        *slot = *slot || inside;
    }
    local
        .into_iter()
        .filter(|(_, inside)| !inside)
        .map(|(name, _)| name)
        .collect()
}

/// Names of the direct dependencies that come from outside the repository.
#[must_use]
pub fn direct(tree: &Tree) -> Vec<String> {
    let mut names = BTreeSet::new();
    for relative in tree
        .files()
        .iter()
        .filter(|path| path.file_name().is_some_and(|name| name == "Cargo.toml"))
    {
        if let Ok(bytes) = tree.read(relative) {
            names.extend(external_in(&Toml::parse(&String::from_utf8_lossy(&bytes))));
        }
    }
    names.into_iter().collect()
}

/// What is wrong between the manifests and `DEPENDENCIES.md`.
#[must_use]
pub fn doc_problems(tree: &Tree) -> Vec<String> {
    let Ok(bytes) = tree.read(Path::new("DEPENDENCIES.md")) else {
        return vec![
            "DEPENDENCIES.md is missing; it lists every direct dependency from outside".to_owned(),
        ];
    };
    let text = String::from_utf8_lossy(&bytes);
    let rows: Vec<Vec<String>> = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('|'))
        .map(|line| {
            line.trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().trim_matches('`').to_owned())
                .collect()
        })
        .collect();
    let complete = |name: &String| {
        rows.iter().any(|row| {
            row.first() == Some(name) && row.len() >= 3 && row.iter().take(3).all(|c| !c.is_empty())
        })
    };
    direct(tree)
        .into_iter()
        .filter(|name| !complete(name))
        .map(|name| format!("dependency `{name}` has no complete row in DEPENDENCIES.md (crate, purpose, reviewed by)"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    const ROOT: &str = "[workspace]\nmembers = [\"crates/a\"]\n\n[workspace.dependencies]\na = { path = \"crates/a\" }\nserde = \"1\"\n";
    const MEMBER: &str = "[package]\nname = \"a\"\n\n[dependencies]\ntime = \"=0.1.45\"\nlocal.workspace = true\nserde.workspace = true\nother = { path = \"../other\" }\n\n[dev-dependencies.extra]\nversion = \"2\"\n\n[dependencies.inner]\npath = \"../inner\"\n";

    fn tree(doc: Option<&str>) -> (TempDir, Tree) {
        let dir = TempDir::new();
        dir.write("Cargo.toml", ROOT);
        dir.write("crates/a/Cargo.toml", MEMBER);
        if let Some(doc) = doc {
            dir.write("DEPENDENCIES.md", doc);
        }
        let tree = dir.tree();
        (dir, tree)
    }

    #[test]
    fn only_dependencies_from_outside_are_listed() {
        let (_dir, tree) = tree(None);
        assert_eq!(direct(&tree), vec!["extra", "serde", "time"]);
    }

    #[test]
    fn a_missing_paper_is_a_problem() {
        let (_dir, tree) = tree(None);
        assert!(
            doc_problems(&tree)
                .iter()
                .any(|p| p.contains("DEPENDENCIES.md"))
        );
    }

    #[test]
    fn a_dependency_without_a_complete_row_is_a_problem() {
        let doc = "| Crate | Purpose | Reviewed by |\n|---|---|---|\n| `time` | clock | reviewer-1 |\n| serde | data |  |\n";
        let (_dir, tree) = tree(Some(doc));
        let problems = doc_problems(&tree);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("serde")));
        assert!(problems.iter().any(|p| p.contains("extra")));
    }

    #[test]
    fn a_complete_paper_has_no_problems() {
        let doc = "| Crate | Purpose | Reviewed by |\n|---|---|---|\n| time | clock | r1 |\n| serde | data | r1 |\n| extra | more | r2 |\n";
        let (_dir, tree) = tree(Some(doc));
        assert_eq!(doc_problems(&tree), Vec::<String>::new());
    }

    #[test]
    fn no_dependencies_need_only_the_paper_to_exist() {
        let dir = TempDir::new();
        dir.write("Cargo.toml", "[workspace]\nmembers = []\n");
        dir.write("DEPENDENCIES.md", "# Dependencies\n\nNone.\n");
        assert_eq!(direct(&dir.tree()), Vec::<String>::new());
        assert_eq!(doc_problems(&dir.tree()), Vec::<String>::new());
    }
}
