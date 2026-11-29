//! The files a command writes: redirections, `tee` and `sed` in place.

use super::commands::Command;
use super::scope::Scope;
use super::words::Word;
use std::path::PathBuf;

/// The files that the redirections of a command write.
pub(super) fn redirected(command: &Command, scope: &Scope<'_>) -> Vec<PathBuf> {
    command
        .redirects
        .iter()
        .filter(|redirect| redirect.op.writes())
        .filter_map(|redirect| redirect.target.as_ref())
        .filter_map(|target| scope.path(target))
        .collect()
}

/// The files that `tee` writes: every word after it that is not an option.
pub(super) fn tee_files(args: &[Word], scope: &Scope<'_>) -> Vec<PathBuf> {
    args.iter()
        .filter(|word| !word.text().is_some_and(|text| text.starts_with('-')))
        .filter_map(|word| scope.path(word))
        .collect()
}

/// The files that `sed` writes: none without an in-place option (`-i`, `-i<suffix>`, a group of options with an `i`,
/// `--in-place` with or without `=suffix`). With one, the words that are not options; the first of them is the script,
/// unless the script was given with `-e`, `-f`, `--expression` or `--file`.
pub(super) fn sed_files(args: &[Word], scope: &Scope<'_>) -> Vec<PathBuf> {
    let texts: Vec<Option<String>> = args.iter().map(Word::text).collect();
    let in_place = texts.iter().flatten().any(|text| {
        text.starts_with("--in-place")
            || (text.starts_with('-') && !text.starts_with("--") && text.contains('i'))
    });
    if !in_place {
        return Vec::new();
    }
    let mut files: Vec<&Word> = Vec::new();
    let mut script_given = false;
    let mut skip = false;
    for (word, text) in args.iter().zip(&texts) {
        if std::mem::take(&mut skip) {
            continue;
        }
        match text.as_deref() {
            Some("-e" | "-f" | "--expression" | "--file") => {
                script_given = true;
                skip = true;
            }
            Some("-l" | "--line-length") => skip = true,
            Some(option)
                if option.starts_with("--expression=") || option.starts_with("--file=") =>
            {
                script_given = true;
            }
            Some(option) if option.starts_with('-') && option != "-" => {}
            _ => files.push(word),
        }
    }
    let skipped = usize::from(!script_given);
    files
        .into_iter()
        .skip(skipped)
        .filter_map(|word| scope.path(word))
        .collect()
}
