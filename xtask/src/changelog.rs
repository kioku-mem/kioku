//! The list of changes: `CHANGELOG.md` has a section for the version of the workspace, and the notes of a release are
//! that section.

use crate::report::Outcome;
use crate::toml::Toml;
use crate::tree::Tree;
use std::path::Path;

/// The file that says what changed in each version.
const FILE: &str = "CHANGELOG.md";

/// The version of the workspace, as the root manifest says it.
fn version(tree: &Tree) -> Option<String> {
    let bytes = tree.read(Path::new("Cargo.toml")).ok()?;
    let manifest = Toml::parse(&String::from_utf8_lossy(&bytes));
    let version = manifest.get("workspace.package", "version")?;
    Some(version.trim_matches('"').to_owned())
}

/// Whether `line` is the heading of `version`: `## <version>`, alone or followed by a space and more text, as a date.
fn heads(line: &str, version: &str) -> bool {
    line.strip_prefix("## ")
        .and_then(|rest| rest.strip_prefix(version))
        .is_some_and(|after| after.is_empty() || after.starts_with(' '))
}

/// The text under the heading of `version` in `text`, without the blank lines around it. The section ends at the next
/// line that starts with `## `, whatever it names: a heading inside a section goes one level down. It is empty when
/// the section says nothing.
#[must_use]
pub fn section(text: &str, version: &str) -> Option<String> {
    let mut lines = text.lines().skip_while(|line| !heads(line, version));
    lines.next()?;
    let body: Vec<&str> = lines.take_while(|line| !line.starts_with("## ")).collect();
    Some(body.join("\n").trim().to_owned())
}

/// The section of `version` in the list of changes, or why there is none to give.
fn current(tree: &Tree, version: &str) -> Result<String, String> {
    let Ok(bytes) = tree.read(Path::new(FILE)) else {
        return Err(format!(
            "{FILE} is missing; it says what changed in each version"
        ));
    };
    match section(&String::from_utf8_lossy(&bytes), version) {
        None => Err(format!(
            "{FILE} has no section `## {version}` for the version of the workspace"
        )),
        Some(body) if body.is_empty() => {
            Err(format!("the section `## {version}` of {FILE} says nothing"))
        }
        Some(body) => Ok(body),
    }
}

/// The version of the workspace has a section in the list of changes, and the section says something.
#[must_use]
pub fn check(tree: &Tree) -> Outcome {
    let Some(version) = version(tree) else {
        return Outcome::skip("changelog", "the workspace names no version");
    };
    match current(tree, &version) {
        Ok(_) => Outcome::ok("changelog"),
        Err(problem) => Outcome::fail("changelog", vec![problem]),
    }
}

/// The notes of a release: the section of the version of the workspace. With a tag, the tag has to name that version.
///
/// # Errors
/// Returns the problem when the tag is not `v` and the version of the workspace, or when the version has no section
/// that says something.
pub fn notes(tree: &Tree, tag: Option<&str>) -> Result<String, String> {
    let Some(version) = version(tree) else {
        return Err("the workspace names no version".to_owned());
    };
    if let Some(tag) = tag
        && tag != format!("v{version}")
    {
        return Err(format!(
            "the tag `{tag}` is not the version of the workspace, `v{version}`"
        ));
    }
    current(tree, &version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::testutil::TempDir;

    const MANIFEST: &str =
        "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.2.0\"\n";

    fn house(changes: Option<&str>) -> TempDir {
        let dir = TempDir::new();
        dir.write("Cargo.toml", MANIFEST);
        if let Some(text) = changes {
            dir.write("CHANGELOG.md", text);
        }
        dir
    }

    #[test]
    fn the_section_of_a_version_is_the_text_up_to_the_next_heading() {
        let text =
            "# Changelog\n\n## 0.2.0 - 2026-12-20\n\n- One.\n- Two.\n\n## 0.1.0\n\n- First.\n";
        assert_eq!(section(text, "0.2.0").as_deref(), Some("- One.\n- Two."));
        assert_eq!(section(text, "0.1.0").as_deref(), Some("- First."));
        assert_eq!(section(text, "0.3.0"), None);
    }

    #[test]
    fn a_heading_one_level_down_stays_in_its_section_and_one_of_the_same_level_ends_it() {
        let text =
            "## 0.2.0\n\n### Added\n\n- One.\n\n## Notes\n\n- Apart.\n\n## 0.1.0\n\n- First.\n";
        assert_eq!(
            section(text, "0.2.0").as_deref(),
            Some("### Added\n\n- One.")
        );
    }

    #[test]
    fn a_heading_of_a_longer_version_is_not_the_heading_of_the_version() {
        let text = "## 0.2.0-rc1\n\n- Early.\n\n## 0.2.01\n\n- Other.\n";
        assert_eq!(section(text, "0.2.0"), None);
    }

    #[test]
    fn the_check_passes_when_the_version_of_the_workspace_has_its_section() {
        let dir = house(Some("# Changelog\n\n## 0.2.0\n\n- One.\n"));
        assert_eq!(check(&dir.tree()).status, Status::Ok);
    }

    #[test]
    fn the_check_fails_without_the_file_without_the_section_and_with_an_empty_section() {
        let absent = check(&house(None).tree());
        assert_eq!(absent.status, Status::Fail);
        assert!(absent.details.concat().contains("is missing"));
        let other = check(&house(Some("# Changelog\n\n## 0.1.0\n\n- First.\n")).tree());
        assert_eq!(other.status, Status::Fail);
        assert!(other.details.concat().contains("## 0.2.0"));
        let empty = check(&house(Some("## 0.2.0\n\n\n## 0.1.0\n\n- First.\n")).tree());
        assert_eq!(empty.status, Status::Fail);
        assert!(empty.details.concat().contains("says nothing"));
    }

    #[test]
    fn a_workspace_with_no_version_is_skipped() {
        let dir = TempDir::new();
        dir.write("Cargo.toml", "[workspace]\nmembers = []\n");
        assert_eq!(check(&dir.tree()).status, Status::Skip);
    }

    #[test]
    fn the_notes_of_a_tag_are_the_section_of_the_version_it_names() {
        let dir = house(Some("## 0.2.0\n\n- One.\n"));
        assert_eq!(notes(&dir.tree(), Some("v0.2.0")).as_deref(), Ok("- One."));
        assert_eq!(notes(&dir.tree(), None).as_deref(), Ok("- One."));
        let other = notes(&dir.tree(), Some("v0.1.0"));
        assert!(other.is_err_and(|problem| problem.contains("`v0.2.0`")));
        let bare = notes(&dir.tree(), Some("0.2.0"));
        assert!(bare.is_err_and(|problem| problem.contains("`v0.2.0`")));
        let silent = notes(
            &house(Some("## 0.1.0\n\n- First.\n")).tree(),
            Some("v0.2.0"),
        );
        assert!(silent.is_err_and(|problem| problem.contains("## 0.2.0")));
    }
}
