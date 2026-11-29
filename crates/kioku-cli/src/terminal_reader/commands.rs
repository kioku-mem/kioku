//! The commands of a text, with their words, redirections and heredocs.

use super::lexer::Parser;
use super::words::Word;
use super::{MAX_DEPTH, TooDeep};

/// What a redirection does with its target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RedirectOp {
    /// `>`: the target is written, and cut to nothing first.
    Out,
    /// `>>`: the target is written at its end.
    Append,
    /// `>|`: the target is written even when the shell does not let it overwrite.
    Clobber,
    /// `&>`: both outputs go to the target.
    Both,
    /// `&>>`: both outputs go to the target, at its end.
    BothAppend,
    /// `<`: the target is read.
    In,
    /// `>&`: an output goes where another descriptor goes, or is closed.
    DupOut,
    /// `<&`: an input comes from another descriptor, or is closed.
    DupIn,
    /// `<>`: the target is opened for reading and writing.
    ReadWrite,
}

impl RedirectOp {
    /// Whether the operator writes a file that its target names.
    pub(crate) fn writes(self) -> bool {
        matches!(
            self,
            Self::Out | Self::Append | Self::Clobber | Self::Both | Self::BothAppend
        )
    }
}

/// A redirection: `[fd]op target`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Redirect {
    /// What it does.
    pub(crate) op: RedirectOp,
    /// The descriptor written right before the operator, as digits.
    pub(crate) fd: Option<String>,
    /// The word after the operator; `None` when the operator is followed by a separator or by nothing.
    pub(crate) target: Option<Word>,
}

/// A heredoc: the lines between its command and its delimiter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Heredoc {
    /// The lines of the body, each with its line break.
    pub(crate) body: String,
    /// Whether the delimiter was written between quotes or after a backslash.
    pub(crate) delimiter_quoted: bool,
    /// Whether the operator was `<<-`, which lets the delimiter line start with tabs.
    pub(crate) strip_tabs: bool,
}

/// What stands between two separators.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Command {
    /// The words, in order; the redirections are not among them.
    pub(crate) words: Vec<Word>,
    /// The redirections, in order.
    pub(crate) redirects: Vec<Redirect>,
    /// The heredocs, in order.
    pub(crate) heredocs: Vec<Heredoc>,
    /// The words of the here-strings (`<<<`), in order.
    pub(crate) here_strings: Vec<Word>,
    /// How many parentheses, substitutions and strings of commands hold this command.
    pub(crate) depth: usize,
    /// Whether the command before it sends it its input through a pipe (`|` or `|&`): it is a later part of a pipeline.
    pub(crate) piped: bool,
}

impl Command {
    /// Whether nothing was read for it.
    pub(crate) fn is_empty(&self) -> bool {
        self.words.is_empty()
            && self.redirects.is_empty()
            && self.heredocs.is_empty()
            && self.here_strings.is_empty()
    }

    /// Every word that is written in it, the targets of its redirections and its here-strings included.
    pub(crate) fn every_word(&self) -> impl Iterator<Item = &Word> {
        self.words
            .iter()
            .chain(self.redirects.iter().filter_map(|r| r.target.as_ref()))
            .chain(self.here_strings.iter())
    }
}

/// Reads the text of a command line, without running anything. `depth` is how deep the text itself sits (0 for the
/// text of a tool call). Parentheses, `$( )`, backticks and strings of commands each add a level, and a text that
/// goes deeper than 100 levels is not read.
///
/// # Errors
/// Returns `TooDeep` when the text nests more than 100 levels.
pub(crate) fn parse(text: &str, depth: usize) -> Result<Vec<Command>, TooDeep> {
    if depth > MAX_DEPTH {
        return Err(TooDeep);
    }
    let chars: Vec<char> = text.chars().collect();
    Ok(Parser::new(&chars, 0, depth, false).run()?.commands)
}
