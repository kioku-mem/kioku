//! What the installer reads in a JSON that the parser of values does not say: whether an object has the same key twice
//! (the parser keeps the last), whether a number would not be written back exactly as it is, and how many hooks of the
//! first version of Kioku the value holds.

use crate::install_shell::{name, parts, simple_commands};
use serde_json::{Map, Value};

/// The name of the program of the first version of Kioku, which started its hooks.
pub(crate) const FIRST_VERSION: &str = "kioku.sh";

/// How many hook commands in the value start the program of the first version.
fn first_version(value: &Value) -> usize {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(name, inner)| match (name.as_str(), inner) {
                ("command", Value::String(command)) => usize::from(starts_first_version(command)),
                _ => first_version(inner),
            })
            .sum(),
        Value::Array(list) => list.iter().map(first_version).sum(),
        _ => 0,
    }
}

/// How many hook commands below the object at `place` of the file (an empty place is the whole file) start the program of the
/// first version. A command somewhere else in the file is not a hook.
pub(crate) fn first_version_at(top: &Map<String, Value>, place: &[String]) -> usize {
    let Some((first, rest)) = place.split_first() else {
        return first_version(&Value::Object(top.clone()));
    };
    top.get(first)
        .and_then(|inner| rest.iter().try_fold(inner, |value, name| value.get(name)))
        .map_or(0, first_version)
}

/// The shells that start the script of the first version when it is their first argument.
const SHELLS: [&str; 4] = ["sh", "bash", "dash", "zsh"];

/// Whether one of the simple commands of a command starts the program of the first version: its program, after the variables
/// that come before it, is called `kioku.sh` in any folder, or it is a shell whose first argument is.
fn starts_first_version(command: &str) -> bool {
    simple_commands(command)
        .unwrap_or_default()
        .iter()
        .filter_map(|words| parts(words))
        .any(|(_, program, after)| {
            name(program) == FIRST_VERSION
                || SHELLS.contains(&name(program))
                    && after
                        .first()
                        .is_some_and(|first| name(first) == FIRST_VERSION)
        })
}

/// What the layout of a text of JSON shows.
#[derive(Debug, Default)]
pub(crate) struct Layout {
    /// The line where a key comes a second time in the same object.
    pub(crate) repeated: Option<usize>,
    /// The line of the first number that the parser cannot keep exactly: a whole number outside the range of 64 bits, or
    /// a number with a point or an exponent and more than 15 digits.
    pub(crate) inexact: Option<usize>,
}

/// The most digits of a number with a point or an exponent that a 64-bit float keeps.
const FLOAT_DIGITS: usize = 15;

/// Whether the parser keeps the number written as `literal` with the value it has.
fn kept_exactly(literal: &str) -> bool {
    if literal.contains(['.', 'e', 'E']) {
        let mantissa = literal.split(['e', 'E']).next().unwrap_or_default();
        let digits = mantissa
            .bytes()
            .filter(u8::is_ascii_digit)
            .skip_while(|digit| *digit == b'0')
            .count();
        digits <= FLOAT_DIGITS
    } else {
        literal.parse::<i64>().is_ok() || literal.parse::<u64>().is_ok()
    }
}

/// Where the walk is: the keys seen so far in each open object (`None` for an open list), whether the next string is a key
/// and the line.
struct Walk {
    open: Vec<Option<Vec<String>>>,
    key_next: bool,
    line: usize,
    found: Layout,
}

impl Walk {
    fn key(&mut self, name: String) {
        let line = self.line;
        let Some(Some(seen)) = self.open.last_mut() else {
            return;
        };
        if seen.contains(&name) {
            self.found.repeated.get_or_insert(line);
        }
        seen.push(name);
    }

    fn number(&mut self, literal: &str) {
        if !kept_exactly(literal) {
            self.found.inexact.get_or_insert(self.line);
        }
    }

    fn step(&mut self, byte: u8) {
        match byte {
            b'\n' => self.line = self.line.saturating_add(1),
            b'{' => {
                self.open.push(Some(Vec::new()));
                self.key_next = true;
            }
            b'[' => {
                self.open.push(None);
                self.key_next = false;
            }
            b'}' | b']' => {
                self.open.pop();
                self.key_next = false;
            }
            b',' => self.key_next = matches!(self.open.last(), Some(Some(_))),
            _ => {}
        }
    }
}

/// The index of the quote that closes the string that opens at `start`.
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start.saturating_add(1);
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' => at = at.saturating_add(2),
            b'"' => return at,
            _ => at = at.saturating_add(1),
        }
    }
    bytes.len()
}

/// Reads the layout of `text`, which has to be valid JSON.
pub(crate) fn layout(text: &str) -> Layout {
    let bytes = text.as_bytes();
    let mut walk = Walk {
        open: Vec::new(),
        key_next: false,
        line: 1,
        found: Layout::default(),
    };
    let mut at = 0;
    let mut number_from: Option<usize> = None;
    while let Some(&byte) = bytes.get(at) {
        if byte == b'"' {
            let end = string_end(bytes, at);
            if walk.key_next {
                walk.key_next = false;
                let literal = text.get(at..=end).unwrap_or_default();
                if let Ok(name) = serde_json::from_str::<String>(literal) {
                    walk.key(name);
                }
            }
            at = end;
        } else {
            walk.step(byte);
            let part = byte.is_ascii_digit() || matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E');
            match (number_from, part) {
                (None, true) if byte.is_ascii_digit() || byte == b'-' => number_from = Some(at),
                (Some(from), false) => {
                    number_from = None;
                    walk.number(text.get(from..at).unwrap_or_default());
                }
                _ => {}
            }
        }
        at = at.saturating_add(1);
    }
    walk.found
}
