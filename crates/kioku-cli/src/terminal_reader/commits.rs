//! Telling a `git commit` from other uses of git, and where it is made.

use super::kioku_orders::base_name;
use super::scope::Scope;
use super::words::Word;
use std::path::PathBuf;

/// The folder where the command at `at` makes a commit: `git`, with its options (`-C <path>` changes the folder,
/// `-c <key=value>` and the lone options are skipped), then exactly `commit` and no `--dry-run` anywhere after it.
/// The folder is the one of the last `-C`, or the one of the scope. `None` when it is not a commit or the folder is
/// not known.
pub(super) fn commit_dir(words: &[Word], at: usize, scope: &Scope<'_>) -> Option<PathBuf> {
    if base_name(words.get(at)?)? != "git" {
        return None;
    }
    let mut dir = scope.dir.clone();
    let mut index = at.saturating_add(1);
    while let Some(text) = words.get(index).and_then(Word::text) {
        if !text.starts_with('-') {
            break;
        }
        match text.as_str() {
            "-C" => {
                let given = words.get(index.saturating_add(1))?;
                dir = scope.path_from(dir.as_deref(), given);
                index = index.saturating_add(2);
            }
            "-c" => index = index.saturating_add(2),
            _ => index = index.saturating_add(1),
        }
    }
    if words.get(index)?.text()? != "commit" {
        return None;
    }
    let dry = words
        .iter()
        .skip(index)
        .any(|word| word.text().as_deref() == Some("--dry-run"));
    if dry { None } else { dir }
}
