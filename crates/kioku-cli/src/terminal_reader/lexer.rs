//! The reading of the text of a command: separators, comments, redirections, heredocs and groups. The words are read
//! by `word_reader`.

use super::commands::{Command, Heredoc, Redirect, RedirectOp};
use super::words::Word;
use super::{MAX_DEPTH, TooDeep};

/// A heredoc whose body is read when its line ends.
pub(super) struct Pending {
    pub(super) command: usize,
    pub(super) slot: usize,
    pub(super) delimiter: String,
    pub(super) strip_tabs: bool,
}

/// What a parser read.
pub(super) struct Parsed {
    /// The commands, with those of the groups among them.
    pub(super) commands: Vec<Command>,
    /// Where the text that was read ends; for a substitution, the place of its closing parenthesis.
    pub(super) end: usize,
    /// Where reading goes on, past the closing parenthesis of a substitution.
    pub(super) next: usize,
}

/// Reads a text of commands. A substitution is read by another parser over the same characters.
pub(super) struct Parser<'a> {
    pub(super) chars: &'a [char],
    pub(super) pos: usize,
    pub(super) depth: usize,
    pub(super) nest: usize,
    inside: bool,
    pub(super) out: Vec<Command>,
    pub(super) current: Command,
    pub(super) pending: Vec<Pending>,
    fd: Option<String>,
    end: Option<usize>,
    /// A pipe was read and the command that it feeds is not finished yet.
    piping: bool,
}

/// Characters that end a word.
pub(super) fn is_meta(c: char) -> bool {
    c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')' | '<' | '>')
}

impl<'a> Parser<'a> {
    /// A parser at `pos` of `chars`; `depth` is the level of the text and `inside` says that a closing parenthesis
    /// that no group opened ends it.
    pub(super) fn new(chars: &'a [char], pos: usize, depth: usize, inside: bool) -> Self {
        Self {
            chars,
            pos,
            depth,
            nest: 0,
            inside,
            out: Vec::new(),
            current: Command::default(),
            pending: Vec::new(),
            fd: None,
            end: None,
            piping: false,
        }
    }

    pub(super) fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    pub(super) fn at(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos.saturating_add(ahead)).copied()
    }

    pub(super) fn advance(&mut self, count: usize) {
        self.pos = self.pos.saturating_add(count).min(self.chars.len());
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(ahead, c)| self.at(ahead) == Some(c))
    }

    /// Reads to the end, or to the parenthesis that closes a substitution.
    pub(super) fn run(mut self) -> Result<Parsed, TooDeep> {
        while self.end.is_none() {
            self.skip_blank();
            let Some(c) = self.peek() else { break };
            let before = self.pos;
            self.step(c)?;
            if self.pos == before {
                self.advance(1);
            }
        }
        self.finish();
        let end = self.end.unwrap_or(self.chars.len());
        Ok(Parsed {
            commands: self.out,
            end,
            next: self.pos,
        })
    }

    /// Spaces, tabs and a backslash before a line break, which joins two lines.
    pub(super) fn skip_blank(&mut self) {
        loop {
            match (self.peek(), self.at(1)) {
                (Some(' ' | '\t' | '\r'), _) => self.advance(1),
                (Some('\\'), Some('\n')) => self.advance(2),
                _ => break,
            }
        }
    }

    fn step(&mut self, c: char) -> Result<(), TooDeep> {
        match c {
            '\n' => {
                self.finish();
                self.advance(1);
                self.read_bodies();
            }
            '#' => self.skip_line(),
            '&' if self.at(1) == Some('>') => self.redirect(c)?,
            '|' => self.pipe(),
            ';' | '&' => {
                self.finish();
                self.piping = false;
                self.advance(1);
            }
            '(' => self.open_group()?,
            ')' => self.close_group(),
            '<' | '>' => self.redirect(c)?,
            _ => self.token()?,
        }
        Ok(())
    }

    fn skip_line(&mut self) {
        while self.peek().is_some_and(|c| c != '\n') {
            self.advance(1);
        }
    }

    /// Puts the command that was read in the list, with the level it was read at.
    fn finish(&mut self) {
        if self.current.is_empty() {
            return;
        }
        let mut command = std::mem::take(&mut self.current);
        command.depth = self.depth.saturating_add(self.nest);
        command.piped = std::mem::take(&mut self.piping);
        self.out.push(command);
    }

    /// A `|`, `|&` or `||`: the first two feed the next command with the one that ended here, the third does not.
    fn pipe(&mut self) {
        self.finish();
        let or = self.at(1) == Some('|');
        self.advance(if or || self.at(1) == Some('&') { 2 } else { 1 });
        self.piping = !or;
    }

    fn open_group(&mut self) -> Result<(), TooDeep> {
        if self.current.is_empty() && self.at(1) == Some('(') {
            self.skip_past("))");
            return Ok(());
        }
        self.finish();
        self.nest = self.nest.saturating_add(1);
        self.advance(1);
        if self.depth.saturating_add(self.nest) > MAX_DEPTH {
            return Err(TooDeep);
        }
        Ok(())
    }

    fn close_group(&mut self) {
        self.finish();
        if self.inside && self.nest == 0 {
            self.end = Some(self.pos);
        } else {
            self.nest = self.nest.saturating_sub(1);
        }
        self.advance(1);
    }

    /// Skips what is not read, `(( ))` and `[[ ]]`, up to and including `closing`, or to the end.
    fn skip_past(&mut self, closing: &str) {
        while self.peek().is_some() && !self.starts_with(closing) {
            self.advance(1);
        }
        self.advance(closing.chars().count());
    }

    /// A word of a command, a descriptor that belongs to the redirection after it, or `[[ ]]`.
    fn token(&mut self) -> Result<(), TooDeep> {
        if self.starts_with("[[") && self.at(2).is_some_and(char::is_whitespace) && self.guards() {
            self.skip_past("]]");
            return Ok(());
        }
        let word = self.word()?;
        if matches!(self.peek(), Some('<' | '>'))
            && let Some(digits) = descriptor(&word)
        {
            self.fd = Some(digits);
            return Ok(());
        }
        self.current.words.push(word);
        Ok(())
    }

    /// Whether what is before a `[[` is nothing or a keyword that a condition follows.
    fn guards(&self) -> bool {
        self.current.words.iter().all(|word| {
            word.text().is_some_and(|text| {
                matches!(
                    text.as_str(),
                    "if" | "elif" | "while" | "until" | "!" | "then" | "do" | "else" | "{" | "time"
                )
            })
        })
    }

    fn redirect(&mut self, first: char) -> Result<(), TooDeep> {
        let fd = self.fd.take();
        if first == '<' && self.starts_with("<<<") {
            self.advance(3);
            self.skip_blank();
            if let Some(word) = self.operand()? {
                self.current.here_strings.push(word);
            }
            return Ok(());
        }
        if first == '<' && self.starts_with("<<") {
            return self.heredoc();
        }
        let op = self.operator(first);
        self.skip_blank();
        let target = self.operand()?;
        self.current.redirects.push(Redirect { op, fd, target });
        Ok(())
    }

    fn operator(&mut self, first: char) -> RedirectOp {
        self.advance(if first == '&' { 2 } else { 1 });
        let next = self.peek();
        let (op, used) = match (first, next) {
            ('&', Some('>')) => (RedirectOp::BothAppend, 1),
            ('&', _) => (RedirectOp::Both, 0),
            ('>', Some('>')) => (RedirectOp::Append, 1),
            ('>', Some('|')) => (RedirectOp::Clobber, 1),
            ('>', Some('&')) => (RedirectOp::DupOut, 1),
            ('>', _) => (RedirectOp::Out, 0),
            ('<', Some('&')) => (RedirectOp::DupIn, 1),
            ('<', Some('>')) => (RedirectOp::ReadWrite, 1),
            _ => (RedirectOp::In, 0),
        };
        self.advance(used);
        op
    }

    /// The word after an operator, if there is one before the next separator.
    pub(super) fn operand(&mut self) -> Result<Option<Word>, TooDeep> {
        match self.peek() {
            None => Ok(None),
            Some(c) if is_meta(c) || c == '#' => Ok(None),
            Some(_) => self.word().map(Some),
        }
    }
}

/// The digits of a word that is a descriptor to put before a redirection: only digits, written with no quotes.
fn descriptor(word: &Word) -> Option<String> {
    let text = word.text()?;
    (word.quoting == super::words::Quoting::Bare
        && !text.is_empty()
        && text.chars().all(|c| c.is_ascii_digit()))
    .then_some(text)
}
