//! The usage of the commands: `kioku help [<command>]` and `--help` anywhere before a `--` on the line. It answers from a
//! table, needs no house and writes nothing.

use crate::args::Command;
use crate::failure::Failure;
use crate::help_admin::{ADMIN, GROUP};
use crate::help_table::{Entry, MEMORY};
use crate::help_tasks::TASKS;
use kioku_core::render::escape_line;
use std::ffi::OsString;
use std::io::Write;

/// Every entry of the three tables.
fn entries() -> impl Iterator<Item = &'static Entry> {
    MEMORY.iter().chain(TASKS).chain(ADMIN)
}

/// The words of the line that name the command whose usage is asked for, when the line asks for a usage: it starts with
/// `help`, or has `--help` before the first `--`. The words are the ones before the first option.
pub(crate) fn asked(args: &[OsString]) -> Option<Vec<String>> {
    let texts: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let end = texts
        .iter()
        .position(|text| text == "--")
        .unwrap_or(texts.len());
    let line = texts.get(..end).unwrap_or_default();
    let first_is_help = line.first().is_some_and(|text| text == "help");
    if !first_is_help && !line.iter().any(|text| text == "--help") {
        return None;
    }
    Some(
        line.iter()
            .skip(usize::from(first_is_help))
            .take_while(|text| !text.starts_with('-'))
            .cloned()
            .collect(),
    )
}

/// The entry that names the most words of `words`: `admin install` for `admin install x`, `save` for `save x`.
fn find(words: &[String]) -> Option<&'static Entry> {
    entries()
        .filter(|entry| {
            let named: Vec<&str> = entry.words.split(' ').collect();
            words.len() >= named.len() && named.iter().zip(words).all(|(name, word)| name == word)
        })
        .max_by_key(|entry| entry.words.split(' ').count())
}

/// The command that prints the usage asked for with `words`.
///
/// # Errors
/// Returns a usage failure when the first word is not a command.
pub(crate) fn command(words: Vec<String>) -> Result<Command, Failure> {
    if let Some(first) = words.first()
        && find(&words).is_none()
    {
        return Err(Failure::usage(format!(
            "unknown command '{}'",
            escape_line(first)
        )));
    }
    Ok(Command::Help { words })
}

/// What a command does, up to its first semicolon or full stop.
fn summary(about: &str) -> &str {
    let clause = about.split_once(';').map_or(about, |(first, _)| first);
    clause.split_once(". ").map_or(clause, |(first, _)| first)
}

/// The text of the usage asked for with `words`: the whole list of commands with none.
fn text(words: &[String]) -> String {
    let Some(entry) = find(words) else {
        return list();
    };
    if entry.words == GROUP {
        return group(entry);
    }
    let lines: Vec<String> = entry
        .usage
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let lead = if at == 0 { "usage:" } else { "   or:" };
            format!("{lead} kioku {line}\n")
        })
        .collect();
    format!("{}\n{}\n", lines.concat(), entry.about)
}

/// The commands, one line each.
fn list() -> String {
    let lines: Vec<String> = entries()
        .filter(|entry| !entry.words.contains(' '))
        .map(|entry| format!("  {:<12}{}\n", entry.words, summary(entry.about)))
        .collect();
    format!(
        "usage: kioku <command> [options]\n\ncommands:\n{}\n\
         kioku help <command>, or --help after a command, says all the forms of that command and its options.\n\
         In every command -- ends the options: what comes after it is text.\n",
        lines.concat()
    )
}

/// The forms of `kioku admin`, the main usage line of each.
fn group(entry: &Entry) -> String {
    let lines: Vec<String> = ADMIN
        .iter()
        .filter(|form| form.words != GROUP)
        .filter_map(|form| form.usage.first())
        .map(|line| format!("  kioku {line}\n"))
        .collect();
    format!(
        "usage: kioku {GROUP} <command> [options]\n\n{}\n\n{}\nkioku help admin <command> says the options of one of them.\n",
        entry.about,
        lines.concat()
    )
}

/// Prints the usage asked for with `words`.
///
/// # Errors
/// Returns a refusal when the output cannot be written.
pub(crate) fn run(words: &[String], out: &mut dyn Write) -> Result<(), Failure> {
    write!(out, "{}", text(words))
        .map_err(|error| Failure::refused(format!("cannot write the output: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::parse;
    use crate::parsed::{FLAGS, WITH_VALUE};

    /// The options that only the installer commands know, and that take a value.
    const INSTALLER: [&str; 8] = [
        "agent",
        "only",
        "home",
        "claude-dir",
        "mode",
        "agent-for",
        "package",
        "answer",
    ];

    /// The words of a usage line before its first argument or option: the words that choose the form of the command.
    fn lead(line: &str) -> Vec<&str> {
        line.split(' ')
            .take_while(|word| !word.starts_with(['<', '[', '-', '"']) && !word.contains('|'))
            .collect()
    }

    /// Whether the reader of the command line accepts `option` after the words `lead` and `more`.
    fn accepts(lead: &[&str], option: &str, valued: bool, more: &[&str]) -> bool {
        let mut args: Vec<OsString> = lead.iter().map(OsString::from).collect();
        args.extend(more.iter().map(OsString::from));
        args.push(OsString::from(format!("--{option}")));
        if valued {
            args.push(OsString::from("x"));
        }
        parse(&args).err().is_none_or(|failure| {
            !failure.message.contains("does not apply to")
                && !failure.message.contains("unknown option")
        })
    }

    /// The names after two dashes in a usage line.
    fn named(line: &str) -> Vec<String> {
        line.split("--")
            .skip(1)
            .map(|rest| {
                rest.chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                    .collect::<String>()
            })
            .filter(|name| !name.is_empty())
            .collect()
    }

    // the usage of a command names every option that the reader of its command line takes, and no option that it does not take:
    // the table is checked against the reader, so an option that arrives later is not left out.
    #[test]
    fn the_usage_of_each_command_names_the_options_it_takes_and_only_those() {
        let valued: Vec<&str> = WITH_VALUE.iter().chain(&INSTALLER).copied().collect();
        for entry in entries().filter(|entry| !entry.usage.is_empty()) {
            let text = entry.usage.join("\n");
            let words = named(&text);
            for option in valued.iter().chain(&FLAGS) {
                let is_valued = valued.contains(option) && !FLAGS.contains(option);
                // `--new` of `save` goes with `--task`.
                let given = entry.usage.iter().any(|line| {
                    let lead = lead(line);
                    accepts(&lead, option, is_valued, &[])
                        || accepts(&lead, option, is_valued, &["--task", "t"])
                });
                let said = words.iter().any(|word| word == option);
                assert_eq!(given, said, "kioku {}: --{option}", entry.words);
            }
        }
    }

    // every command that the reader takes has its entry, and a word that is not a command has none.
    #[test]
    fn a_line_finds_the_entry_with_the_most_words_it_names() {
        let words = |list: &[&str]| {
            list.iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>()
        };
        let found = find(&words(&["admin", "drawer", "add", "x"])).map(|entry| entry.words);
        assert_eq!(found, Some("admin drawer add"));
        assert_eq!(
            find(&words(&["admin", "bogus"])).map(|entry| entry.words),
            Some("admin")
        );
        assert!(find(&words(&["bogus"])).is_none());
    }
}
