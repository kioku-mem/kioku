//! The `ascii` and `size` checks.

use crate::report::Outcome;
use crate::tree::Tree;
use std::path::Path;

/// Most lines of program code in a Rust file, not counting its trailing test module.
pub const PROGRAM_CAP: usize = 300;
/// Most lines in a Rust file, test module included.
pub const TOTAL_CAP: usize = 800;

fn has_component(path: &Path, name: &str) -> bool {
    path.components().any(|part| part.as_os_str() == name)
}

/// Every file is plain ASCII, except under a folder named `fixtures`.
#[must_use]
pub fn ascii(tree: &Tree) -> Outcome {
    let mut problems = Vec::new();
    for relative in tree
        .files()
        .iter()
        .filter(|path| !has_component(path, "fixtures"))
    {
        let name = relative.to_string_lossy();
        if !name.is_ascii() {
            problems.push(format!("{name}: file name has a letter outside ASCII"));
        }
        let Ok(bytes) = tree.read(relative) else {
            problems.push(format!("{name}: cannot be read"));
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        for (index, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            if let Some((column, found)) = line.chars().enumerate().find(|(_, c)| !c.is_ascii()) {
                let (row, column) = (index.saturating_add(1), column.saturating_add(1));
                problems.push(format!(
                    "{name}:{row}:{column}: letter outside ASCII (U+{:04X})",
                    u32::from(found)
                ));
            }
        }
    }
    Outcome::from_problems("ascii", problems)
}

/// Every Rust file stays under the line caps.
#[must_use]
pub fn size(tree: &Tree) -> Outcome {
    let mut problems = Vec::new();
    for relative in tree
        .files()
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
    {
        let Ok(bytes) = tree.read(relative) else {
            problems.push(format!("{}: cannot be read", relative.display()));
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        for problem in size_problems(relative, &text) {
            problems.push(format!("{}: {problem}", relative.display()));
        }
    }
    Outcome::from_problems("size", problems)
}

fn size_problems(path: &Path, text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    let mut found = Vec::new();
    if total > TOTAL_CAP {
        found.push(format!("{total} lines in total; the cap is {TOTAL_CAP}"));
    }
    if !has_component(path, "tests") {
        let program = test_module_start(&lines).unwrap_or(total);
        if program > PROGRAM_CAP {
            found.push(format!(
                "{program} lines before the test module; the cap is {PROGRAM_CAP}"
            ));
        }
    }
    found
}

/// The index of the `#[cfg(test)]` line that opens a test module, if there is one.
fn test_module_start(lines: &[&str]) -> Option<usize> {
    lines.iter().enumerate().find_map(|(at, line)| {
        if !line.starts_with("#[cfg(test)]") {
            return None;
        }
        let next = lines
            .iter()
            .skip(at.saturating_add(1))
            .find(|l| !l.trim_start().starts_with("#["))?;
        let item = next.trim_start();
        let opens_module = ["mod ", "pub mod ", "pub(crate) mod "]
            .iter()
            .any(|start| item.starts_with(start));
        opens_module.then_some(at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::testutil::TempDir;

    fn lines(count: usize) -> String {
        "// filler\n".repeat(count)
    }

    fn with_tests(code: usize, tests: usize) -> String {
        format!(
            "{}#[cfg(test)]\nmod tests {{\n{}}}\n",
            lines(code),
            lines(tests)
        )
    }

    fn size_of(name: &str, text: &str) -> Outcome {
        let dir = TempDir::new();
        dir.write(name, text);
        size(&dir.tree())
    }

    #[test]
    fn a_letter_outside_ascii_fails_with_its_place() {
        let dir = TempDir::new();
        dir.write("src/a.rs", "// fine\n// caf\u{e9}\n");
        let out = ascii(&dir.tree());
        assert_eq!(out.status, Status::Fail);
        assert!(
            out.details[0].starts_with("src/a.rs:2:7:"),
            "{:?}",
            out.details
        );
        assert!(out.details[0].contains("U+00E9"));
    }

    #[test]
    fn a_fixtures_folder_binary_files_and_plain_ascii_pass() {
        let dir = TempDir::new();
        dir.write("crates/x/fixtures/otro.txt", "caf\u{e9}\n");
        dir.write_bytes("logo.bin", &[0, 233, 255]);
        dir.write("a.txt", "plain\n");
        assert_eq!(ascii(&dir.tree()).status, Status::Ok);
    }

    #[test]
    fn bytes_that_are_not_text_but_have_no_nul_fail() {
        let dir = TempDir::new();
        dir.write_bytes("a.txt", b"caf\xe9\n");
        assert_eq!(ascii(&dir.tree()).status, Status::Fail);
    }

    #[test]
    fn a_file_name_outside_ascii_fails() {
        let dir = TempDir::new();
        dir.write("notes-caf\u{e9}.txt", "plain\n");
        let out = ascii(&dir.tree());
        assert_eq!(out.status, Status::Fail);
        assert!(out.details[0].starts_with("notes-caf"));
    }

    #[test]
    fn program_lines_over_the_cap_fail_and_the_cap_itself_passes() {
        assert_eq!(size_of("src/a.rs", &lines(300)).status, Status::Ok);
        let out = size_of("src/a.rs", &lines(301));
        assert_eq!(out.status, Status::Fail);
        assert!(out.details[0].contains("301"), "{:?}", out.details);
    }

    #[test]
    fn the_trailing_test_module_is_not_counted_against_the_program_cap() {
        assert_eq!(
            size_of("src/a.rs", &with_tests(100, 600)).status,
            Status::Ok
        );
        assert_eq!(
            size_of("src/a.rs", &with_tests(301, 10)).status,
            Status::Fail
        );
    }

    #[test]
    fn the_total_cap_applies_to_everything() {
        assert_eq!(
            size_of("src/a.rs", &with_tests(100, 697)).status,
            Status::Ok
        );
        assert_eq!(
            size_of("src/a.rs", &with_tests(100, 700)).status,
            Status::Fail
        );
    }

    #[test]
    fn in_a_tests_folder_only_the_total_cap_counts() {
        assert_eq!(
            size_of("crates/x/tests/t.rs", &lines(800)).status,
            Status::Ok
        );
        assert_eq!(
            size_of("crates/x/tests/t.rs", &lines(801)).status,
            Status::Fail
        );
    }

    #[test]
    fn a_cfg_test_attribute_that_does_not_open_a_module_is_not_a_test_module() {
        let text = format!("#[cfg(test)]\nuse std::fmt;\n{}", lines(300));
        assert_eq!(size_of("src/a.rs", &text).status, Status::Fail);
    }

    #[test]
    fn files_that_are_not_rust_are_not_measured() {
        assert_eq!(size_of("README.md", &lines(2000)).status, Status::Ok);
    }
}
