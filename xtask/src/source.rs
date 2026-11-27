//! The `cheats` and `main-thin` checks on Rust source files.

use crate::report::Outcome;
use crate::tree::Tree;
use std::path::Path;

fn rust_files(tree: &Tree) -> impl Iterator<Item = &Path> {
    tree.files()
        .iter()
        .map(std::path::PathBuf::as_path)
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
}

/// No ignored tests and no placeholders that stand in for real code.
#[must_use]
pub fn cheats(tree: &Tree) -> Outcome {
    // Joined at run time so this file does not contain what it looks for.
    let banned = [
        (["#[", "ignore"].concat(), "ignored test"),
        (["to", "do!"].concat(), "placeholder macro"),
        (["un", "implemented!"].concat(), "placeholder macro"),
    ];
    let mut problems = Vec::new();
    for relative in rust_files(tree) {
        let Ok(bytes) = tree.read(relative) else {
            continue;
        };
        for (index, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for (pattern, what) in &banned {
                if code.contains(pattern.as_str()) {
                    problems.push(format!(
                        "{}:{}: {what}",
                        relative.display(),
                        index.saturating_add(1)
                    ));
                }
            }
        }
    }
    Outcome::from_problems("cheats", problems)
}

/// A `main.rs` only starts the program; the logic lives in the library.
#[must_use]
pub fn main_thin(tree: &Tree) -> Outcome {
    const ALLOWED: [&str; 8] = ["use ", "//", "fn main", "#[", "#![", "}", ")", "]"];
    let mut problems = Vec::new();
    for relative in
        rust_files(tree).filter(|path| path.file_name().is_some_and(|name| name == "main.rs"))
    {
        let Ok(bytes) = tree.read(relative) else {
            continue;
        };
        for (index, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            let top_level = !line.is_empty() && !line.starts_with(char::is_whitespace);
            if top_level && !ALLOWED.iter().any(|start| line.starts_with(start)) {
                let number = index.saturating_add(1);
                problems.push(format!(
                    "{}:{number}: main.rs holds more than `main`; move it to the library",
                    relative.display()
                ));
            }
        }
    }
    Outcome::from_problems("main-thin", problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::testutil::TempDir;

    fn cheats_in(text: &str) -> Outcome {
        let dir = TempDir::new();
        dir.write("src/lib.rs", text);
        cheats(&dir.tree())
    }

    fn main_in(text: &str) -> Outcome {
        let dir = TempDir::new();
        dir.write("src/main.rs", text);
        main_thin(&dir.tree())
    }

    #[test]
    fn an_ignored_test_fails() {
        let text = ["#[test]\n#[", "ignore]\nfn skipped() {}\n"].concat();
        let out = cheats_in(&text);
        assert_eq!(out.status, Status::Fail);
        assert!(out.details[0].starts_with("src/lib.rs:2:"));
    }

    #[test]
    fn an_ignored_test_with_a_reason_fails_too() {
        let text = ["#[", "ignore = \"slow\"]\nfn skipped() {}\n"].concat();
        assert_eq!(cheats_in(&text).status, Status::Fail);
    }

    #[test]
    fn placeholders_fail() {
        for name in ["to", "un"] {
            let text = format!(
                "fn a() {{\n    {name}{}!()\n}}\n",
                if name == "to" { "do" } else { "implemented" }
            );
            assert_eq!(cheats_in(&text).status, Status::Fail, "{text}");
        }
    }

    #[test]
    fn a_comment_that_mentions_them_is_fine() {
        let text = ["// a to", "do! would be rejected\n#[test]\nfn kept() {}\n"].concat();
        assert_eq!(cheats_in(&text).status, Status::Ok);
    }

    #[test]
    fn a_normal_test_passes() {
        assert_eq!(cheats_in("#[test]\nfn kept() {}\n").status, Status::Ok);
    }

    #[test]
    fn a_thin_main_passes() {
        let text = "//! Entry point.\n\nuse std::process::ExitCode;\n\nfn main() -> ExitCode {\n    ExitCode::SUCCESS\n}\n";
        assert_eq!(main_in(text).status, Status::Ok);
    }

    #[test]
    fn a_main_that_defines_other_items_fails() {
        for item in [
            "fn helper() {}",
            "struct Args;",
            "mod logic;",
            "pub fn run() {}",
            "const N: u8 = 1;",
            "impl Args {}",
        ] {
            let out = main_in(&format!("fn main() {{}}\n\n{item}\n"));
            assert_eq!(out.status, Status::Fail, "{item}");
        }
    }
}
