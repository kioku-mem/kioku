//! What the installer reads in a JSON that the parser of values does not say: whether an object has the same key twice
//! (the parser keeps the last), whether the keys of an object are out of the order in which the program writes them, and
//! how many hooks of the first version of Kioku the value holds.

/// The name of the program of the first version of Kioku, which started its hooks.
pub(crate) const FIRST_VERSION: &str = "kioku.sh";

/// How many hook commands in the value start the program of the first version.
pub(crate) fn first_version(value: &serde_json::Value) -> usize {
    use serde_json::Value;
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

fn starts_first_version(command: &str) -> bool {
    command
        .split_whitespace()
        .map(|word| word.trim_matches(['"', '\'']))
        .any(|word| word == FIRST_VERSION || word.ends_with(&format!("/{FIRST_VERSION}")))
}

/// What the layout of a text of JSON shows.
#[derive(Debug, Default)]
pub(crate) struct Layout {
    /// The line where a key comes a second time in the same object.
    pub(crate) repeated: Option<usize>,
    /// Whether some object has its keys out of the alphabetical order that the program writes them in.
    pub(crate) unsorted: bool,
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
        } else if seen.last().is_some_and(|last| *last > name) {
            self.found.unsorted = true;
        }
        seen.push(name);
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
        }
        at = at.saturating_add(1);
    }
    walk.found
}
