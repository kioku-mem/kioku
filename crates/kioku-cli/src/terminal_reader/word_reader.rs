//! The reading of one word: quotes, escapes, substitutions and what stands for itself.

use super::lexer::{Parser, is_meta};
use super::words::{Builder, Word};
use super::{MAX_DEPTH, TooDeep};

impl Parser<'_> {
    /// Reads a word: the characters up to a separator, with their quotes, escapes and substitutions.
    pub(super) fn word(&mut self) -> Result<Word, TooDeep> {
        let mut builder = Builder::default();
        while let Some(c) = self.peek() {
            if is_meta(c) {
                break;
            }
            match c {
                '\\' => self.escape(&mut builder),
                '\'' => {
                    self.advance(1);
                    let text = self.until('\'');
                    builder.single(text);
                }
                '"' => self.double(&mut builder)?,
                '`' => self.backticks(&mut builder, false)?,
                '$' => self.dollar(&mut builder)?,
                _ => {
                    builder.bare(c);
                    self.advance(1);
                }
            }
        }
        Ok(builder.finish())
    }

    /// A backslash outside quotes: the next character stands for itself, and a line break joins the lines.
    fn escape(&mut self, builder: &mut Builder) {
        match self.at(1) {
            Some('\n') => self.advance(2),
            Some(next) => {
                builder.escaped(next);
                self.advance(2);
            }
            None => self.advance(1),
        }
    }

    /// The text up to the closing `quote`, which is left behind.
    fn until(&mut self, quote: char) -> String {
        let mut text = String::new();
        while let Some(c) = self.peek() {
            self.advance(1);
            if c == quote {
                break;
            }
            text.push(c);
        }
        text
    }

    fn dollar(&mut self, builder: &mut Builder) -> Result<(), TooDeep> {
        match self.at(1) {
            Some('(') => self.substitution(builder, false),
            Some('{') => {
                self.braces(builder, false);
                Ok(())
            }
            Some('\'') => {
                self.advance(2);
                let text = self.until('\'');
                builder.single(text);
                Ok(())
            }
            Some('"') => {
                self.advance(1);
                self.double(builder)
            }
            _ => {
                builder.bare('$');
                self.advance(1);
                Ok(())
            }
        }
    }

    /// The text between double quotes, where `$( )`, backticks and variables still work.
    fn double(&mut self, builder: &mut Builder) -> Result<(), TooDeep> {
        builder.marks_double();
        self.advance(1);
        while let Some(c) = self.peek() {
            match c {
                '"' => {
                    self.advance(1);
                    break;
                }
                '\\' => match self.at(1) {
                    Some(next @ ('$' | '`' | '"' | '\\')) => {
                        builder.escaped_in_double(next);
                        self.advance(2);
                    }
                    Some('\n') => self.advance(2),
                    _ => {
                        builder.double('\\');
                        self.advance(1);
                    }
                },
                '`' => self.backticks(builder, true)?,
                '$' if self.at(1) == Some('(') => self.substitution(builder, true)?,
                '$' if self.at(1) == Some('{') => self.braces(builder, true),
                _ => {
                    builder.double(c);
                    self.advance(1);
                }
            }
        }
        Ok(())
    }

    /// `${ ... }`, kept as text up to its closing brace.
    fn braces(&mut self, builder: &mut Builder, in_double: bool) {
        while let Some(c) = self.peek() {
            if in_double {
                builder.double(c);
            } else {
                builder.bare(c);
            }
            self.advance(1);
            if c == '}' {
                break;
            }
        }
    }

    /// The level that a substitution opened here sits at.
    fn inner_depth(&self) -> Result<usize, TooDeep> {
        let depth = self.depth.saturating_add(self.nest).saturating_add(1);
        if depth > MAX_DEPTH {
            return Err(TooDeep);
        }
        Ok(depth)
    }

    /// `$( ... )`: read by another parser over the same characters, starting after the `$(`.
    fn substitution(&mut self, builder: &mut Builder, in_double: bool) -> Result<(), TooDeep> {
        let depth = self.inner_depth()?;
        self.advance(2);
        let start = self.pos;
        let parsed = Parser::new(self.chars, start, depth, true).run()?;
        self.pos = parsed.next;
        let text = self
            .chars
            .get(start..parsed.end)
            .map_or_default(|chars| chars.iter().collect());
        builder.substitution(in_double, text, parsed.commands);
        Ok(())
    }

    /// A pair of backticks: what is between them, with the escapes taken off, is read as a text of commands.
    fn backticks(&mut self, builder: &mut Builder, in_double: bool) -> Result<(), TooDeep> {
        let depth = self.inner_depth()?;
        self.advance(1);
        let mut inner: Vec<char> = Vec::new();
        while let Some(c) = self.peek() {
            self.advance(1);
            match c {
                '`' => break,
                '\\' => match self.peek() {
                    Some(next @ ('`' | '\\' | '$')) => {
                        inner.push(next);
                        self.advance(1);
                    }
                    _ => inner.push('\\'),
                },
                _ => inner.push(c),
            }
        }
        let parsed = Parser::new(&inner, 0, depth, false).run()?;
        builder.substitution(in_double, inner.iter().collect(), parsed.commands);
        Ok(())
    }
}
