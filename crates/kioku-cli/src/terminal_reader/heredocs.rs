//! Heredocs: the `<<` and `<<-` redirections and the bodies that follow the line which opens them.

use super::TooDeep;
use super::commands::Heredoc;
use super::lexer::{Parser, Pending};

impl Parser<'_> {
    pub(super) fn heredoc(&mut self) -> Result<(), TooDeep> {
        self.advance(2);
        let strip_tabs = self.peek() == Some('-');
        if strip_tabs {
            self.advance(1);
        }
        self.skip_blank();
        let Some(word) = self.operand()? else {
            return Ok(());
        };
        self.pending.push(Pending {
            command: self.out.len(),
            slot: self.current.heredocs.len(),
            delimiter: word.text().unwrap_or_default(),
            strip_tabs,
        });
        self.current.heredocs.push(Heredoc {
            body: String::new(),
            delimiter_quoted: word.is_quoted(),
            strip_tabs,
        });
        Ok(())
    }

    /// Reads the body of every heredoc that the line which just ended opened.
    pub(super) fn read_bodies(&mut self) {
        for pending in std::mem::take(&mut self.pending) {
            let body = self.read_body(&pending.delimiter, pending.strip_tabs);
            let heredoc = self
                .out
                .get_mut(pending.command)
                .and_then(|command| command.heredocs.get_mut(pending.slot));
            if let Some(heredoc) = heredoc {
                heredoc.body = body;
            }
        }
    }

    fn read_body(&mut self, delimiter: &str, strip_tabs: bool) -> String {
        let mut body = String::new();
        while self.pos < self.chars.len() {
            let mut end = self.pos;
            while self.chars.get(end).is_some_and(|c| *c != '\n') {
                end = end.saturating_add(1);
            }
            let line: String = self
                .chars
                .get(self.pos..end)
                .map_or_default(|chars| chars.iter().collect());
            self.pos = end.saturating_add(1).min(self.chars.len());
            let compared = if strip_tabs {
                line.trim_start_matches('\t')
            } else {
                line.as_str()
            };
            if compared == delimiter {
                break;
            }
            body.push_str(&line);
            body.push('\n');
        }
        body
    }
}
