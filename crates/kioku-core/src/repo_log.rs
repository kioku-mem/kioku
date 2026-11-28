//! The last commits of the repository of a drawer, asked of git with a clean environment and a time limit.

use crate::brief::Commit;
use crate::repo_commit::{git, repository_of};
use rusqlite::Connection;
use std::path::Path;

/// How many letters of a hash are kept.
const HASH_LETTERS: usize = 7;

/// Reads the commits git lists, one to a line as `hash`, a NUL and `subject`.
fn parse(text: &str) -> Vec<Commit> {
    text.lines()
        .filter_map(|line| line.split_once('\0'))
        .map(|(hash, subject)| Commit {
            hash: hash.chars().take(HASH_LETTERS).collect(),
            subject: subject.to_owned(),
        })
        .collect()
}

/// The last `count` commits of the repository that holds the folder of `drawer`, newest first. Nothing when the
/// drawer has no folder, the folder is not in a repository, the repository has no commit or git does not answer.
pub(crate) fn last_commits(
    conn: &Connection,
    home: &Path,
    drawer: &str,
    count: usize,
) -> Vec<Commit> {
    let Ok(Some(repository)) = repository_of(conn, home, drawer) else {
        return Vec::new();
    };
    let number = count.to_string();
    let args = [
        "-c",
        "core.fsmonitor=false",
        "log",
        "-n",
        number.as_str(),
        "--no-color",
        "--no-show-signature",
        "--format=%H%x00%s",
    ];
    git(&repository, &args).map_or_else(Vec::new, |text| parse(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_git_gives_seven_letters_of_the_hash_and_the_subject() {
        let text = format!(
            "{}\0Fix the roof\n{}\0Odd \u{1b} subject\n",
            "a".repeat(40),
            "b".repeat(40)
        );
        assert_eq!(
            parse(&text),
            [
                Commit {
                    hash: "aaaaaaa".to_owned(),
                    subject: "Fix the roof".to_owned()
                },
                Commit {
                    hash: "bbbbbbb".to_owned(),
                    subject: "Odd \u{1b} subject".to_owned()
                },
            ]
        );
        assert!(parse("garbage").is_empty());
    }
}
