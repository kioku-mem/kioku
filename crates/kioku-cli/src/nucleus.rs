//! The notes of a session: up to eight lines, each with a key, and the rung. This module says what they are, how a
//! text becomes a line and how a file holds them; it touches no disk.

use crate::failure::Failure;
use kioku_core::render::escape_line;
use std::fmt::Write as _;

/// The most lines the notes of a session hold.
pub(crate) const MOST_LINES: usize = 8;
/// The most letters in the text of a line.
pub(crate) const MOST_TEXT_LETTERS: usize = 200;
/// The most letters in a key or in the name of who brought a pending line.
pub(crate) const MOST_WORD_LETTERS: usize = 24;
const HEADER: &str = "kioku-session 1\n";

/// What a line is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    /// How to work.
    Agreement,
    /// What is left to check.
    Pending,
}

/// One line of the notes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Line {
    pub(crate) key: String,
    pub(crate) kind: Kind,
    pub(crate) from: Option<String>,
    pub(crate) text: String,
}

/// The task where the session goes. A fixed one stays until another take moves it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Rung {
    pub(crate) task: String,
    pub(crate) fixed: bool,
}

/// Everything a session keeps: the rung, which is not a line, and the lines.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Notes {
    pub(crate) rung: Option<Rung>,
    pub(crate) lines: Vec<Line>,
}

fn is_word(text: &str) -> bool {
    let mut letters = text.chars();
    letters
        .next()
        .is_some_and(|first| first.is_alphanumeric() || first == '_')
        && letters.all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        && text.chars().count() <= MOST_WORD_LETTERS
}

fn shown(text: &str) -> String {
    escape_line(&text.chars().take(40).collect::<String>())
}

/// A key: one word of letters, digits, `-` and `_`, kept in lowercase.
///
/// # Errors
/// Returns a usage failure when the text is not a key.
pub(crate) fn key(text: &str) -> Result<String, Failure> {
    let word = text.trim().to_lowercase();
    if is_word(&word) {
        return Ok(word);
    }
    Err(Failure::usage(format!(
        "the key '{}' does not work: use one word of letters, digits, - and _, up to {MOST_WORD_LETTERS} letters, for example check-tests",
        shown(text)
    )))
}

/// The name of who brought a pending line: one word, shaped like a key.
///
/// # Errors
/// Returns a usage failure that speaks of who, when the text is not one word.
pub(crate) fn who(text: &str) -> Result<String, Failure> {
    let word = text.trim().to_lowercase();
    if is_word(&word) {
        return Ok(word);
    }
    Err(Failure::usage(format!(
        "'{}' does not work to say who brought it: use one word of letters, digits, - and _, up to {MOST_WORD_LETTERS} letters, for example reviewer",
        shown(text)
    )))
}

/// The text of a line: one line of 1 to 200 letters.
///
/// # Errors
/// Returns a usage failure when the text is blank, has a line break or is too long.
pub(crate) fn text(given: &str) -> Result<String, Failure> {
    let text = given.trim();
    if text.is_empty() {
        return Err(Failure::usage("the text cannot be empty: write the line"));
    }
    if text.contains(['\n', '\r']) {
        return Err(Failure::usage(
            "the text goes in one line, with no line breaks",
        ));
    }
    let letters = text.chars().count();
    if letters > MOST_TEXT_LETTERS {
        return Err(Failure::usage(format!(
            "the text does not fit ({letters} letters): {MOST_TEXT_LETTERS} at most, one sentence"
        )));
    }
    Ok(text.to_owned())
}

impl Line {
    fn label(&self) -> String {
        match (&self.kind, &self.from) {
            (Kind::Agreement, _) => "agreement".to_owned(),
            (Kind::Pending, Some(from)) => format!("pending, from {}", escape_line(from)),
            (Kind::Pending, None) => "pending, yours".to_owned(),
        }
    }

    /// The line as the notes show it, without the dash that starts it in a list.
    pub(crate) fn shown(&self) -> String {
        format!(
            "{} ({}): {}",
            escape_line(&self.key),
            self.label(),
            escape_line(&self.text)
        )
    }
}

impl Notes {
    /// Puts a line: it replaces the one with its key, or it is added when there is room. Returns the line it
    /// replaced.
    ///
    /// # Errors
    /// Returns a refusal that says the way forward when the notes are full and the key is new.
    pub(crate) fn put(&mut self, line: Line) -> Result<Option<Line>, Failure> {
        if let Some(slot) = self.lines.iter_mut().find(|held| held.key == line.key) {
            return Ok(Some(std::mem::replace(slot, line)));
        }
        if self.lines.len() >= MOST_LINES {
            return Err(Failure::refused(format!(
                "the notes of this session are full ({MOST_LINES} of {MOST_LINES}): drop a line you no longer need with `kioku session drop <key>`, or change one by giving its key again; the keys are {}",
                self.keys()
            )));
        }
        self.lines.push(line);
        Ok(None)
    }

    /// Takes a line out by its key and returns it.
    ///
    /// # Errors
    /// Returns a refusal that names the key and the keys there are when no line has it.
    pub(crate) fn take_out(&mut self, key: &str) -> Result<Line, Failure> {
        match self.lines.iter().position(|held| held.key == key) {
            Some(at) => Ok(self.lines.remove(at)),
            None => Err(Failure::refused(format!(
                "there is no line with the key '{}' in the notes of this session; the keys are {}",
                escape_line(key),
                self.keys()
            ))),
        }
    }

    fn keys(&self) -> String {
        if self.lines.is_empty() {
            return "none: the notes are empty".to_owned();
        }
        let keys: Vec<String> = self.lines.iter().map(|l| escape_line(&l.key)).collect();
        keys.join(", ")
    }

    /// Notes where the session goes. A fixed rung does not move unless `fixing`.
    pub(crate) fn note_rung(&mut self, task: &str, fixing: bool) {
        if self.rung.as_ref().is_some_and(|rung| rung.fixed) && !fixing {
            return;
        }
        self.rung = Some(Rung {
            task: task.to_owned(),
            fixed: fixing,
        });
    }

    /// Whether there is nothing to keep: no line and no rung.
    pub(crate) fn is_blank(&self) -> bool {
        self.lines.is_empty() && self.rung.is_none()
    }

    /// The file that holds these notes.
    pub(crate) fn encode(&self) -> String {
        let mut out = HEADER.to_owned();
        if let Some(rung) = &self.rung {
            let how = if rung.fixed { "fixed" } else { "loose" };
            writeln!(out, "rung {} {how}", rung.task).ok();
        }
        for line in &self.lines {
            let kind = match line.kind {
                Kind::Agreement => "agreement",
                Kind::Pending => "pending",
            };
            let from = line.from.as_deref().unwrap_or("-");
            writeln!(out, "line {} {kind} {from} {}", line.key, line.text).ok();
        }
        out
    }

    /// The notes a file holds, or `None` when the file is not made by `encode`.
    pub(crate) fn decode(content: &str) -> Option<Self> {
        let mut notes = Self::default();
        for record in content.strip_prefix(HEADER)?.split_terminator('\n') {
            if record.starts_with("rung ") {
                notes.rung = Some(rung_from(record, notes.rung.as_ref())?);
            } else {
                let line = line_from(record)?;
                if notes.lines.len() >= MOST_LINES || notes.lines.iter().any(|l| l.key == line.key)
                {
                    return None;
                }
                notes.lines.push(line);
            }
        }
        Some(notes)
    }
}

fn rung_from(record: &str, before: Option<&Rung>) -> Option<Rung> {
    let mut parts = record.split(' ').skip(1);
    let (task, how) = (parts.next()?, parts.next()?);
    let plain = !task.is_empty() && !task.chars().any(|c| c.is_control() || c.is_whitespace());
    let fixed = match how {
        "fixed" => true,
        "loose" => false,
        _ => return None,
    };
    (plain && parts.next().is_none() && before.is_none()).then(|| Rung {
        task: task.to_owned(),
        fixed,
    })
}

fn line_from(record: &str) -> Option<Line> {
    let mut parts = record.splitn(5, ' ');
    if parts.next()? != "line" {
        return None;
    }
    let (key, kind, from, text) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let kind = match kind {
        "agreement" => Kind::Agreement,
        "pending" => Kind::Pending,
        _ => return None,
    };
    let from = match from {
        "-" => None,
        name if is_word(name) && name == name.to_lowercase() => Some(name.to_owned()),
        _ => return None,
    };
    let sound = is_word(key)
        && key == key.to_lowercase()
        && !text.is_empty()
        && !text.contains('\r')
        && text.chars().count() <= MOST_TEXT_LETTERS;
    sound.then(|| Line {
        key: key.to_owned(),
        kind,
        from,
        text: text.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(key: &str, text: &str) -> Line {
        Line {
            key: key.to_owned(),
            kind: Kind::Agreement,
            from: None,
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_key_is_one_short_word_kept_in_lowercase() {
        assert_eq!(key(" Check-Y ").ok().as_deref(), Some("check-y"));
        assert!(key("with space").is_err());
        assert!(key("#one").is_err());
        assert!(key("-x").is_err());
        assert!(key(&"k".repeat(25)).is_err());
        assert!(key(&"k".repeat(24)).is_ok());
    }

    #[test]
    fn the_text_counts_letters_and_stays_in_one_line() {
        assert!(text(&"\u{f1}".repeat(200)).is_ok());
        assert!(text(&"\u{f1}".repeat(201)).is_err());
        assert!(text("  ").is_err());
        assert!(text("two\nlines").is_err());
        assert!(text("one\rtwo").is_err());
        assert_eq!(text("  a line ").ok().as_deref(), Some("a line"));
    }

    #[test]
    fn the_file_round_trips_with_the_rung_and_odd_texts() {
        let mut notes = Notes::default();
        notes.note_rung("home-ab12", true);
        notes
            .put(line("one", "text with  spaces and a tab\there"))
            .ok();
        notes.put(line("two", "esc \u{1b}[31m end")).ok();
        let again = Notes::decode(&notes.encode());
        assert_eq!(again, Some(notes));
    }

    #[test]
    fn a_file_that_is_not_ours_does_not_decode() {
        for content in [
            "",
            "{half",
            "[1, 2]",
            "kioku-session 1",
            "kioku-session 1\nline one agreement\n",
            "kioku-session 1\nline one other - text\n",
            "kioku-session 1\nline One agreement - text\n",
            "kioku-session 1\nline one agreement - a\nline one pending - b\n",
            "kioku-session 1\nrung home-ab12 maybe\n",
            "kioku-session 1\nrung home-ab12 fixed\nrung home-cd34 loose\n",
            "kioku-session 1\n\nline one agreement - a\n",
        ] {
            assert_eq!(Notes::decode(content), None, "{content:?}");
        }
    }

    #[test]
    fn the_ninth_key_does_not_fit_and_a_known_key_changes_in_place() {
        let mut notes = Notes::default();
        for n in 0..MOST_LINES {
            assert!(notes.put(line(&format!("k{n}"), "x")).is_ok());
        }
        assert!(notes.put(line("extra", "x")).is_err());
        let old = notes.put(line("k3", "changed")).ok().flatten();
        assert_eq!(old.map(|l| l.text), Some("x".to_owned()));
        assert_eq!(notes.lines.len(), MOST_LINES);
    }

    #[test]
    fn a_fixed_rung_moves_only_when_it_is_fixed_again() {
        let mut notes = Notes::default();
        notes.note_rung("home-aaaa", false);
        notes.note_rung("home-bbbb", false);
        assert_eq!(
            notes.rung.as_ref().map(|r| r.task.as_str()),
            Some("home-bbbb")
        );
        notes.note_rung("home-cccc", true);
        notes.note_rung("home-dddd", false);
        assert_eq!(
            notes.rung.as_ref().map(|r| r.task.as_str()),
            Some("home-cccc")
        );
        notes.note_rung("home-eeee", true);
        assert_eq!(
            notes.rung.as_ref().map(|r| r.task.as_str()),
            Some("home-eeee")
        );
    }
}
