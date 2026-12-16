//! The library: `docs/` has the shape that the web of the project reads. Each section is a folder with an index,
//! every page is named by the index of its folder, every name and relative link leads to a file, and every page
//! starts with its title and a paragraph that says what it holds.

use crate::report::Outcome;
use crate::tree::Tree;
use std::collections::BTreeSet;

/// The folder of the library.
const ROOT: &str = "docs/";
/// The name of an index: the one of the library and the one of each section.
const INDEX: &str = "README.md";

/// The paths of the files of the tree, written with `/`.
fn names(tree: &Tree) -> BTreeSet<String> {
    tree.files()
        .iter()
        .map(|path| {
            path.components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect()
}

/// Whether `name` is a page: the index of the library, or a Markdown file in a folder below it. A file beside the
/// index, such as a paper of design, is not.
fn is_page(name: &str) -> bool {
    let markdown = std::path::Path::new(name)
        .extension()
        .is_some_and(|extension| extension == "md");
    name.strip_prefix(ROOT)
        .is_some_and(|rest| markdown && (rest == INDEX || rest.contains('/')))
}

/// The lines of a text that are outside blocks of code, numbered from 1, with the code inside a line taken out.
fn prose(text: &str) -> Vec<(usize, String)> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            let outside: String = line.split('`').step_by(2).collect();
            out.push((index.saturating_add(1), outside));
        }
    }
    out
}

/// The targets of the links of a line: what is between `](` and `)`.
fn links(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        let after = rest.get(at.saturating_add(2)..).unwrap_or_default();
        let Some(end) = after.find(')') else {
            break;
        };
        found.push(after.get(..end).unwrap_or_default().to_owned());
        rest = after.get(end..).unwrap_or_default();
    }
    found
}

/// The file a relative link of `page` leads to, without its anchor; `None` for a link that is not relative or that
/// climbs above the root.
fn resolve(page: &str, target: &str) -> Option<String> {
    let path = target.split('#').next().unwrap_or_default();
    if path.is_empty() || target.contains("://") || target.starts_with("mailto:") {
        return None;
    }
    let mut parts: Vec<&str> = page.split('/').collect();
    parts.pop();
    for piece in path.split('/') {
        match piece {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Whether `name` is a file or a folder of the tree.
fn exists(files: &BTreeSet<String>, name: &str) -> bool {
    files.contains(name)
        || files
            .iter()
            .any(|file| file.starts_with(&format!("{name}/")))
}

/// The index that has to name `page`: the one of its folder, or for an index the one of the folder above.
fn index_of(page: &str) -> Option<String> {
    let (folder, file) = page.rsplit_once('/')?;
    if file != INDEX {
        return Some(format!("{folder}/{INDEX}"));
    }
    let (above, _) = folder.rsplit_once('/')?;
    Some(format!("{above}/{INDEX}"))
}

/// Whether the line is an entry of an index: `- [Title](file.md): ...`.
fn is_entry(page: &str, line: &str) -> bool {
    page.ends_with(INDEX) && line.starts_with("- [")
}

/// The problems of the first lines of a page: its title, a blank line and a paragraph that says what it holds.
fn opening(page: &str, text: &str) -> Option<String> {
    let mut lines = text.lines();
    let title = lines.next().unwrap_or_default();
    if title
        .strip_prefix("# ")
        .is_none_or(|rest| rest.trim().is_empty())
    {
        return Some(format!("{page}: the first line is not its title"));
    }
    let blank = lines.next().unwrap_or_default();
    let phrase = lines.next().unwrap_or_default();
    let starts = phrase.chars().next();
    let markup = starts.is_none_or(|c| "#-*+|>`<0123456789 ".contains(c));
    (!blank.is_empty() || markup).then(|| {
        format!("{page}: the title is not followed by a paragraph that says what it holds")
    })
}

/// Checks the shape of `docs/`.
#[must_use]
pub fn check(tree: &Tree) -> Outcome {
    let files = names(tree);
    let pages: Vec<&String> = files.iter().filter(|name| is_page(name)).collect();
    if pages.is_empty() {
        return Outcome::skip("docs", "there is no library");
    }
    let mut problems = Vec::new();
    let mut named = BTreeSet::new();
    for page in &pages {
        let Ok(bytes) = tree.read(std::path::Path::new(page.as_str())) else {
            problems.push(format!("{page}: cannot be read"));
            continue;
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        problems.extend(opening(page, &text));
        for (number, line) in prose(&text) {
            for target in links(&line) {
                let Some(file) = resolve(page, &target) else {
                    continue;
                };
                if is_entry(page, &line) {
                    if !files.contains(&file) {
                        problems.push(format!(
                            "{page}:{number}: the index names {target}, which does not exist"
                        ));
                    }
                    named.insert(file);
                } else if !exists(&files, &file) {
                    let shown = target.split('#').next().unwrap_or_default();
                    problems.push(format!(
                        "{page}:{number}: the link {shown} leads to nothing"
                    ));
                }
            }
        }
    }
    for page in &pages {
        if let Some(index) = index_of(page)
            && is_page(&index)
            && !named.contains(page.as_str())
        {
            problems.push(format!("{page}: no line of {index} names it"));
        }
    }
    Outcome::from_problems("docs", problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::testutil::TempDir;

    const TOP: &str = "# Docs\n\nThe library.\n\n- [Start](start/README.md): the first steps.\n";
    const INDEX: &str =
        "# Start\n\nThe first steps.\n\n- [Install](install.md): put it on the machine.\n";
    const PAGE: &str = "# Install\n\nHow to put it on the machine.\n\nSee [the start](README.md#start) and \
                        [the code](../../src/lib.rs).\n";

    fn library() -> TempDir {
        let dir = TempDir::new();
        dir.write("src/lib.rs", "//! Code.\n");
        dir.write("docs/README.md", TOP);
        dir.write("docs/DESIGN.md", "Not a page.\n");
        dir.write("docs/start/README.md", INDEX);
        dir.write("docs/start/install.md", PAGE);
        dir
    }

    fn problems(dir: &TempDir) -> String {
        let outcome = check(&dir.tree());
        assert_eq!(
            outcome.status == Status::Fail,
            !outcome.details.is_empty(),
            "{outcome:?}"
        );
        outcome.details.join("\n")
    }

    #[test]
    fn a_library_in_its_shape_passes_and_a_project_without_one_is_skipped() {
        let dir = library();
        assert_eq!(check(&dir.tree()).status, Status::Ok, "{}", problems(&dir));
        let bare = TempDir::new();
        bare.write("src/lib.rs", "//! Code.\n");
        assert_eq!(check(&bare.tree()).status, Status::Skip);
    }

    #[test]
    fn a_page_or_a_section_that_no_index_names_fails() {
        let dir = library();
        dir.write(
            "docs/start/loose.md",
            "# Loose\n\nA page that nobody names.\n",
        );
        dir.write("docs/guides/README.md", "# Guides\n\nHow to do things.\n");
        let found = problems(&dir);
        assert!(
            found.contains("docs/start/loose.md: no line of docs/start/README.md names it"),
            "{found}"
        );
        assert!(
            found.contains("docs/guides/README.md: no line of docs/README.md names it"),
            "{found}"
        );
    }

    #[test]
    fn an_index_that_names_a_file_that_does_not_exist_fails() {
        let dir = library();
        dir.write(
            "docs/start/README.md",
            &format!("{INDEX}- [Gone](gone.md): a page that is not there.\n"),
        );
        let found = problems(&dir);
        assert!(
            found.contains("docs/start/README.md:6: the index names gone.md, which does not exist"),
            "{found}"
        );
    }

    #[test]
    fn a_relative_link_to_nothing_fails_and_one_in_code_or_outside_does_not() {
        let dir = library();
        dir.write(
            "docs/start/install.md",
            &format!(
                "{PAGE}\nSee [the guide](../guides/none.md#top), [a site](https://example.com) and [here](#top).\n\n\
                 ```text\n[not a link](nowhere.md)\n```\n\nAnd `[code](nowhere.md)` too.\n"
            ),
        );
        let found = problems(&dir);
        assert!(
            found.contains("docs/start/install.md:7: the link ../guides/none.md leads to nothing"),
            "{found}"
        );
        assert!(!found.contains("nowhere"), "{found}");
        assert!(!found.contains("example.com"), "{found}");
        assert_eq!(found.lines().count(), 1, "{found}");
    }

    #[test]
    fn a_page_without_its_title_or_its_phrase_fails() {
        let dir = library();
        dir.write("docs/start/install.md", "How to put it on the machine.\n");
        let found = problems(&dir);
        assert!(
            found.contains("docs/start/install.md: the first line is not its title"),
            "{found}"
        );
        for text in [
            "# Install\n\n- a list\n",
            "# Install\n\n## Steps\n",
            "# Install\n",
            "# Install\nHow to put it\non the machine.\n",
        ] {
            dir.write("docs/start/install.md", text);
            let found = problems(&dir);
            assert!(
                found.contains("docs/start/install.md: the title is not followed by a paragraph that says what it holds"),
                "{text:?}: {found}"
            );
        }
    }
}
