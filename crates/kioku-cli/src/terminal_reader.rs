//! The reader of terminal commands: what a line of commands writes, which commits it makes and which orders of Kioku it
//! holds, all without running it. It is the only reader of terminal commands of the program.
//!
//! Its interface has two layers. `parse` splits a text into commands, each with its words (and how each was written),
//! its heredocs, its here-strings and its redirections. `read` turns a text into a `Reading`: the files written, the
//! folders where a commit was made and whether the ladder was moved or a task taken, everything taken from what
//! `parse` gives. A text that nests more than 100 levels is not read at all.
#![allow(
    dead_code,
    unused_imports,
    reason = "the interface is wider than what the hook of the end of a turn uses: the next hooks read the same words"
)]

mod calls;
mod calls_tests;
mod commands;
mod commits;
mod heredocs;
mod kioku_orders;
mod lexer;
mod parse_tests;
mod prefix;
mod reading_tests;
mod scope;
mod word_reader;
mod words;
mod writes;

pub(crate) use calls::{
    Call, Role, body_expands, call_of, every, feeders, feeds_an_expansion, role, word_expands,
    writes_a_file,
};
pub(crate) use commands::parse;
pub(crate) use commands::{Command, Heredoc, Redirect, RedirectOp};
pub(crate) use kioku_orders::{MOVING, Order, classify, saves};
pub(crate) use scope::clean;
pub(crate) use words::{Part, Quoting, Word};

use scope::Scope;
use std::path::PathBuf;

/// The deepest a text may nest: parentheses, `$( )`, backticks and strings of commands (`bash -c`) each add a level.
pub(crate) const MAX_DEPTH: usize = 100;

/// The longest command that is read, in bytes: 64 KiB. A longer one is not read at all, because what the reader costs
/// grows with the size of the text many times over.
pub(crate) const MAX_COMMAND: usize = 65_536;

/// A text that nests more than `MAX_DEPTH` levels, which is not read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TooDeep;

/// What a line of commands does.
#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct Reading {
    /// The files it writes, as clean absolute paths, in order.
    pub(crate) writes: Vec<PathBuf>,
    /// The folders where it makes a commit, in order.
    pub(crate) commits: Vec<PathBuf>,
    /// Whether it holds an order of Kioku that moves the ladder.
    pub(crate) moves: bool,
    /// Whether it holds `kioku take`.
    pub(crate) takes: bool,
    /// Whether it holds an order of Kioku that saves something (`save`, `supersede`, `open`, `pin`, `note` or
    /// `session agree`).
    pub(crate) saves: bool,
    /// How many `kioku jot` orders it holds: a jot writes a note outside the ladder, and it is not one of the orders that
    /// `saves` tells, but the watch of Antigravity takes it for saving.
    pub(crate) jots: usize,
}

/// Reads a line of commands that runs in `dir` (`None` when it is not known). `lookup` gives the variables of the
/// environment. A text that cannot be read, because it nests too deep or is longer than `MAX_COMMAND` bytes, gives
/// nothing.
pub(crate) fn read(
    text: &str,
    dir: Option<PathBuf>,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Reading {
    if text.len() > MAX_COMMAND {
        return Reading::default();
    }
    let Ok(commands) = parse(text, 0) else {
        return Reading::default();
    };
    let mut walk = Walk {
        scope: Scope::new(dir, lookup),
        reading: Reading::default(),
    };
    walk.commands(&commands, true);
    walk.reading
}

struct Walk<'a> {
    scope: Scope<'a>,
    reading: Reading,
}

impl Walk<'_> {
    /// Goes through the commands in order. With `full` unset only the orders of Kioku are looked for, which is what
    /// is done inside substitutions and strings of commands.
    fn commands(&mut self, commands: &[Command], full: bool) {
        for command in commands {
            self.command(command, full);
        }
    }

    fn command(&mut self, command: &Command, full: bool) {
        for word in command.every_word() {
            for inside in word.substitutions() {
                self.commands(inside, false);
            }
        }
        let at = prefix::command_index(&command.words, &mut self.scope, full);
        self.orders(command, at);
        if full {
            self.effects(command, at);
        }
    }

    fn orders(&mut self, command: &Command, at: usize) {
        match kioku_orders::order_at(&command.words, at) {
            Some(Order::Moves) => self.reading.moves = true,
            Some(Order::Takes) => self.reading.takes = true,
            Some(Order::Other) | None => {}
        }
        if kioku_orders::saves_at(&command.words, at) {
            self.reading.saves = true;
        }
        if kioku_orders::jots_at(&command.words, at) {
            self.reading.jots = self.reading.jots.saturating_add(1);
        }
        let Some(script) = kioku_orders::shell_string(&command.words, at) else {
            return;
        };
        if let Ok(inside) = parse(&script, command.depth.saturating_add(1)) {
            self.commands(&inside, false);
        }
    }

    fn effects(&mut self, command: &Command, at: usize) {
        let written = writes::redirected(command, &self.scope);
        self.reading.writes.extend(written);
        let Some(name) = command.words.get(at).and_then(kioku_orders::base_name) else {
            return;
        };
        let args = command
            .words
            .get(at.saturating_add(1)..)
            .unwrap_or_default();
        match name.as_str() {
            "cd" => self.scope.change_dir(args),
            "git" => {
                if let Some(dir) = commits::commit_dir(&command.words, at, &self.scope) {
                    self.reading.commits.push(dir);
                }
            }
            "tee" => self
                .reading
                .writes
                .extend(writes::tee_files(args, &self.scope)),
            "sed" => self
                .reading
                .writes
                .extend(writes::sed_files(args, &self.scope)),
            _ => {}
        }
    }
}
