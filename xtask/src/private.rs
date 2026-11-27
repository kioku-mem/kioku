//! The `private` check: nothing in the repository may point at its authors or their machines.

use crate::report::Outcome;
use crate::runner::Runner;
use crate::scan::{self, MarkSet};
use crate::terms::{Hit, Mode, Terms};
use crate::tree::Tree;
use std::path::Path;

/// How the list of private terms is set up.
#[derive(Debug)]
pub enum Setup {
    /// No usable list; the text says how to declare one.
    Missing(String),
    /// The list is switched off on purpose.
    Disabled,
    /// A list was read.
    Loaded(Terms),
}

const HOW_TO_DECLARE: &str = "the list of private terms is not declared; set KIOKU_PRIVATE_TERMS or run \
`git config kioku.privateTerms <absolute path to the list>`; the value none skips the list (see CONTRIBUTING.md)";

/// The declared list location: the environment first, then `git config kioku.privateTerms`.
#[must_use]
pub fn declared(
    env: &dyn Fn(&str) -> Option<String>,
    runner: &dyn Runner,
    dir: &Path,
) -> Option<String> {
    if let Some(value) = env("KIOKU_PRIVATE_TERMS").filter(|v| !v.trim().is_empty()) {
        return Some(value);
    }
    let ran = runner
        .run("git", &["config", "--get", "kioku.privateTerms"], dir)
        .ok()?;
    let value = ran.output.trim().to_owned();
    (ran.success() && !value.is_empty()).then_some(value)
}

/// Turns the declared location into a usable setup. The value `none` switches the list off.
#[must_use]
pub fn setup(declared: Option<String>) -> Setup {
    let value = declared
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());
    let Some(value) = value else {
        return Setup::Missing(HOW_TO_DECLARE.to_owned());
    };
    if value == "none" {
        return Setup::Disabled;
    }
    match std::fs::read_to_string(&value) {
        Ok(text) => Setup::Loaded(Terms::parse(&text)),
        Err(_) => Setup::Missing(
            "the declared list of private terms cannot be read; use an absolute path to an existing file \
(see CONTRIBUTING.md)"
                .to_owned(),
        ),
    }
}

fn describe(hit: Hit) -> String {
    match hit {
        Hit::Term(number) => format!("private term (line {number} of the list)"),
        Hit::Group(number) => format!("words of a private group (line {number} of the list)"),
    }
}

/// What is wrong with one line of text, without repeating the text itself.
#[must_use]
pub fn line_findings(text: &str, terms: Option<&Terms>, marks: MarkSet) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(terms) = terms {
        found.extend(terms.find(text, Mode::Content).into_iter().map(describe));
    }
    found.extend(
        scan::line(text, marks)
            .into_iter()
            .map(|kind| kind.describe().to_owned()),
    );
    found
}

/// Checks every file name and every line of every text file.
#[must_use]
pub fn check(tree: &Tree, setup: &Setup) -> Vec<Outcome> {
    let terms = match setup {
        Setup::Loaded(terms) => Some(terms),
        Setup::Missing(_) | Setup::Disabled => None,
    };
    let mut outcomes = Vec::new();
    let mut problems = Vec::new();
    match setup {
        Setup::Missing(why) => problems.push(why.clone()),
        Setup::Disabled => outcomes.push(Outcome::skip(
            "private-list",
            "the list is switched off by configuration",
        )),
        Setup::Loaded(_) => {}
    }
    for relative in tree.files() {
        let name = relative.to_string_lossy();
        if let Some(terms) = terms {
            for hit in terms.find(&name, Mode::Name) {
                problems.push(format!("{name}: file name has a {}", describe(hit)));
            }
        }
        match tree.read(relative) {
            Err(error) => problems.push(format!("{name}: cannot be read: {error}")),
            Ok(bytes) if bytes.contains(&0) => {}
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                for (index, line) in text.lines().enumerate() {
                    for finding in line_findings(line, terms, MarkSet::Content) {
                        problems.push(format!("{name}:{}: {finding}", index.saturating_add(1)));
                    }
                }
            }
        }
    }
    outcomes.push(Outcome::from_problems("private", problems));
    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::runner::fake::Fake;
    use crate::testutil::TempDir;

    fn loaded() -> Setup {
        Setup::Loaded(Terms::parse("zorblax\ngroup: alpha beta\n"))
    }

    fn last(outcomes: &[Outcome]) -> &Outcome {
        outcomes.last().unwrap()
    }

    fn private(files: &[(&str, &str)], setup: &Setup) -> Vec<Outcome> {
        let dir = TempDir::new();
        for (name, text) in files {
            dir.write(name, text);
        }
        check(&dir.tree(), setup)
    }

    #[test]
    fn a_clean_tree_passes() {
        let out = private(&[("src/a.rs", "// Counts items.\n")], &loaded());
        assert_eq!((last(&out).id, last(&out).status), ("private", Status::Ok));
    }

    #[test]
    fn a_listed_term_in_a_file_fails_without_repeating_it() {
        let out = private(
            &[("src/a.rs", "fn a() {}\n// built on the zorblax box\n")],
            &loaded(),
        );
        let found = last(&out);
        assert_eq!(found.status, Status::Fail);
        assert!(
            found.details[0].starts_with("src/a.rs:2:"),
            "{:?}",
            found.details
        );
        assert!(!found.details.join(" ").contains("zorblax"));
    }

    #[test]
    fn a_listed_term_in_a_file_name_fails() {
        let out = private(&[("notes/zorblax_plan.txt", "fine\n")], &loaded());
        assert_eq!(last(&out).status, Status::Fail);
        assert!(last(&out).details[0].starts_with("notes/zorblax_plan.txt:"));
    }

    #[test]
    fn two_words_of_a_group_on_one_line_fail() {
        let out = private(&[("a.txt", "alpha\nalpha and beta\n")], &loaded());
        assert_eq!(last(&out).status, Status::Fail);
        assert!(last(&out).details[0].starts_with("a.txt:2:"));
    }

    #[test]
    fn a_home_path_an_address_and_an_author_mark_fail() {
        let path = ["/", "home", "/", "alice"].concat();
        let mail = ["alice", "@", "mail", ".", "org"].concat();
        let mark = ["Co-Authored", "-By: X"].concat();
        for text in [path, mail, mark] {
            let out = private(&[("a.txt", &format!("{text}\n"))], &loaded());
            assert_eq!(last(&out).status, Status::Fail, "{text}");
        }
    }

    #[test]
    fn a_reserved_email_domain_passes() {
        let out = private(
            &[("a.txt", "dev@kioku.invalid and someone@example.com\n")],
            &loaded(),
        );
        assert_eq!(last(&out).status, Status::Ok);
    }

    #[test]
    fn binary_files_are_not_read_as_text() {
        let dir = TempDir::new();
        dir.write_bytes("blob.bin", b"zorblax\0zorblax");
        assert_eq!(last(&check(&dir.tree(), &loaded())).status, Status::Ok);
    }

    #[test]
    fn a_missing_list_fails_and_says_how_to_declare_it() {
        let out = private(
            &[("a.txt", "fine\n")],
            &Setup::Missing("not declared: run git config kioku.privateTerms".into()),
        );
        assert_eq!(last(&out).status, Status::Fail);
        assert!(last(&out).details[0].contains("git config kioku.privateTerms"));
    }

    #[test]
    fn a_disabled_list_is_skipped_aloud_but_the_other_scans_still_run() {
        let clean = private(&[("a.txt", "zorblax\n")], &Setup::Disabled);
        assert_eq!(
            (clean[0].id, clean[0].status),
            ("private-list", Status::Skip)
        );
        assert_eq!(last(&clean).status, Status::Ok);
        let path = ["/", "home", "/", "alice"].concat();
        let bad = private(&[("a.txt", &format!("{path}\n"))], &Setup::Disabled);
        assert_eq!(last(&bad).status, Status::Fail);
    }

    #[test]
    fn setup_reads_the_declared_file_and_understands_none() {
        let dir = TempDir::new();
        dir.write("terms.txt", "zorblax\n");
        let path = dir.path().join("terms.txt").display().to_string();
        assert!(matches!(setup(Some(path)), Setup::Loaded(_)));
        assert!(matches!(setup(Some("none".into())), Setup::Disabled));
        assert!(matches!(
            setup(Some(dir.path().join("absent.txt").display().to_string())),
            Setup::Missing(_)
        ));
        assert!(matches!(setup(None), Setup::Missing(_)));
        assert!(matches!(setup(Some("  ".into())), Setup::Missing(_)));
    }

    #[test]
    fn the_environment_wins_over_git_config() {
        let fake = Fake::new(&[("config --get kioku.privateTerms", Some((0, "from-git\n")))]);
        let here = Path::new(".");
        let from_env = declared(
            &|name| (name == "KIOKU_PRIVATE_TERMS").then(|| "from-env".to_owned()),
            &fake,
            here,
        );
        assert_eq!(from_env.as_deref(), Some("from-env"));
        assert_eq!(
            declared(&|_| None, &fake, here).as_deref(),
            Some("from-git")
        );
        let empty = declared(&|_| Some(String::new()), &fake, here);
        assert_eq!(empty.as_deref(), Some("from-git"));
    }

    #[test]
    fn nothing_declared_anywhere_is_none() {
        let fake = Fake::new(&[("config --get kioku.privateTerms", Some((1, "")))]);
        assert_eq!(declared(&|_| None, &fake, Path::new(".")), None);
    }
}
