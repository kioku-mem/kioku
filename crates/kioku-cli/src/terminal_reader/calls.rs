//! What a hook that stands before a command asks of the reader: which commands are orders of Kioku and what they say,
//! every command that a line holds (those read inside substitutions and strings of commands too), what feeds a command
//! through a pipe, whether a command sends its output to a file, and whether a text would be changed by the shell
//! before a program got it. All of it comes from the one reading that `parse` makes.

use super::commands::{Command, Redirect, RedirectOp};
use super::kioku_orders::{base_name, is_kioku, shell_string};
use super::prefix::command_index;
use super::scope::Scope;
use super::words::{Part, Word};
use super::{TooDeep, parse};

/// The commands that may go with an order of Kioku in a line that is rewritten: they change nothing it needs.
const COMPANIONS: [&str; 4] = ["cd", "true", ":", "echo"];

/// An order of Kioku that a command holds: the word after `kioku` and the one after that, as text; an empty text when
/// the word is not there or is not known without running something.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Call {
    /// The word right after `kioku`.
    pub(crate) order: String,
    /// The word after that.
    pub(crate) next: String,
}

/// What a command is for a line that has an order of Kioku in it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Role {
    /// An order of Kioku.
    Kioku,
    /// `cd`, `export`, `true`, `:`, `echo`, or nothing but assignments: they go with an order of Kioku.
    Companion,
    /// Anything else.
    Other,
}

/// Where the word that names the command is: after the assignments and the wrappers of the closed list.
fn command_at(command: &Command) -> usize {
    let lookup = |_: &str| None;
    command_index(&command.words, &mut Scope::new(None, &lookup), false)
}

/// The order of Kioku that the command holds, when its command word is `kioku`, `kioku.exe`, or a path ending in one.
pub(crate) fn call_of(command: &Command) -> Option<Call> {
    let at = command_at(command);
    if !is_kioku(&base_name(command.words.get(at)?)?) {
        return None;
    }
    let text = |ahead: usize| {
        command
            .words
            .get(at.saturating_add(ahead))
            .and_then(Word::text)
            .unwrap_or_default()
    };
    Some(Call {
        order: text(1),
        next: text(2),
    })
}

/// What the command is for a line that has an order of Kioku in it.
pub(crate) fn role(command: &Command) -> Role {
    let Some(first) = command
        .words
        .iter()
        .find(|word| word.assignment().is_none())
    else {
        let plain = command.heredocs.is_empty() && command.here_strings.is_empty();
        return if plain || command.words.is_empty() {
            Role::Companion
        } else {
            Role::Other
        };
    };
    let name = first.text();
    if name.as_deref() == Some("export") {
        return Role::Companion;
    }
    if call_of(command).is_some() {
        return Role::Kioku;
    }
    let named = command
        .words
        .get(command_at(command))
        .and_then(Word::text)
        .is_some_and(|text| COMPANIONS.contains(&text.as_str()));
    if named { Role::Companion } else { Role::Other }
}

/// Every command that the commands hold: themselves, those read inside their substitutions and those read inside the
/// string of a `bash -c` or `sh -c`. A command that runs a string is kept without its words, only with its redirections.
/// What `ssh` or `eval` would run is not read.
///
/// # Errors
/// Returns `TooDeep` when a string of commands nests more than 100 levels.
pub(crate) fn every(commands: &[Command]) -> Result<Vec<Command>, TooDeep> {
    let mut found = Vec::new();
    for command in commands {
        gather(command, &mut found)?;
    }
    Ok(found)
}

fn gather(command: &Command, found: &mut Vec<Command>) -> Result<(), TooDeep> {
    match shell_string(&command.words, command_at(command)) {
        Some(script) => {
            found.push(Command {
                redirects: command.redirects.clone(),
                ..Command::default()
            });
            for inner in parse(&script, command.depth.saturating_add(1))? {
                gather(&inner, found)?;
            }
        }
        None => found.push(command.clone()),
    }
    for word in command.every_word() {
        for inside in word.substitutions() {
            for inner in inside {
                gather(inner, found)?;
            }
        }
    }
    Ok(())
}

/// The commands before the one at `index` in its pipeline, the nearest first.
pub(crate) fn feeders(commands: &[Command], index: usize) -> Vec<&Command> {
    let mut found = Vec::new();
    let mut at = index;
    while at > 0 && commands.get(at).is_some_and(|command| command.piped) {
        at = at.saturating_sub(1);
        found.extend(commands.get(at));
    }
    found
}

/// Whether the output of the command goes to a file: a redirection of the standard output (or of both outputs) to a
/// target that is not a descriptor, not `/dev/...` and not a word that is read without running something. Redirections
/// of other descriptors (`2>`), and of the input, do not count.
pub(crate) fn writes_a_file(command: &Command) -> bool {
    command.redirects.iter().any(sends_output_to_a_file)
}

fn sends_output_to_a_file(redirect: &Redirect) -> bool {
    let output = matches!(
        redirect.op,
        RedirectOp::Out
            | RedirectOp::Append
            | RedirectOp::Clobber
            | RedirectOp::Both
            | RedirectOp::BothAppend
            | RedirectOp::DupOut
    );
    if !output || redirect.fd.as_deref().is_some_and(|fd| fd != "1") {
        return false;
    }
    let Some(target) = &redirect.target else {
        return false;
    };
    let Some(text) = target.text() else {
        return true;
    };
    if redirect.op == RedirectOp::DupOut && is_descriptor(&text) {
        return false;
    }
    !text.starts_with("/dev/")
}

/// A descriptor to duplicate, or `-` to close one: digits with an optional `-` after them.
fn is_descriptor(text: &str) -> bool {
    let digits = text.strip_suffix('-').unwrap_or(text);
    text == "-" || (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
}

/// Whether a character after a `$` makes an expansion: a letter, a digit, `_`, `{`, `(`, `?`, `$`, `@`, `*`, `#`, `!`
/// or `-`.
fn starts_expansion(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '_' | '{' | '(' | '?' | '$' | '@' | '*' | '#' | '!' | '-')
}

/// Whether the shell would change a text before a program got it: a `$` that starts an expansion. A backtick is not
/// looked for here: the reader makes every backtick, closed or not, a substitution, and a substitution is a part of its
/// own (see `word_expands`).
fn text_expands(text: &str) -> bool {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '$' && chars.clone().next().is_some_and(starts_expansion) {
            return true;
        }
    }
    false
}

/// Whether the shell would change a word: in the text that is not between single quotes and not after a backslash, a
/// `$` that starts an expansion or a backtick, and every substitution (`$( )` and backticks).
pub(crate) fn word_expands(word: &Word) -> bool {
    word.parts.iter().any(|part| match part {
        Part::Open(text) => text_expands(text),
        Part::Literal(_) => false,
        Part::Substitution { .. } => true,
    })
}

/// Whether the shell would change the body of a heredoc whose delimiter has no quotes: the same as in a word, and a
/// backslash before `$`, a backtick, another backslash or a line break takes the next character out of it.
pub(crate) fn body_expands(body: &str) -> bool {
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if matches!(chars.clone().next(), Some('$' | '`' | '\\' | '\n')) => {
                chars.next();
            }
            '`' => return true,
            '$' if chars.clone().next().is_some_and(starts_expansion) => return true,
            _ => {}
        }
    }
    false
}

/// Whether the shell would change anything that a command and the commands that feed it through a pipe say: their words,
/// their here-strings and the bodies of their heredocs whose delimiter has no quotes. A redirection of the input and
/// what is between single quotes are not looked at.
pub(crate) fn feeds_an_expansion(command: &Command, before: &[&Command]) -> bool {
    std::iter::once(command)
        .chain(before.iter().copied())
        .any(|each| {
            each.words.iter().any(word_expands)
                || each.here_strings.iter().any(word_expands)
                || each
                    .heredocs
                    .iter()
                    .any(|doc| !doc.delimiter_quoted && body_expands(&doc.body))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_kioku_exe_with_unix_or_windows_paths() {
        for line in [
            "kioku.exe session show",
            "KIOKU.EXE save --drawer home",
            "C:/Users/ana/.local/bin/kioku.exe brief",
            "'C:\\Users\\ana\\.local\\bin\\kioku.exe' take t1",
        ] {
            let parsed = parse(line, 0).expect("parse");
            let first = parsed.first().expect("command");
            assert!(call_of(first).is_some(), "{line}");
        }
    }
}
