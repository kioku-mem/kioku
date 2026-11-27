//! A reader for the small part of TOML that the checks need.

/// One `key = value` line and the section it sits in.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Section header without brackets, empty before the first header.
    pub section: String,
    /// The key as written, without quotes.
    pub key: String,
    /// The value as written; multi-line values are joined with spaces.
    pub value: String,
}

/// The sections and entries of a manifest.
#[derive(Debug, Default)]
pub struct Toml {
    sections: Vec<String>,
    entries: Vec<Entry>,
}

impl Toml {
    /// Reads TOML text. Lines it does not understand are skipped.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut toml = Self::default();
        let mut section = String::new();
        let lines: Vec<&str> = text.lines().collect();
        let mut at = 0;
        while let Some(raw) = lines.get(at) {
            at = at.saturating_add(1);
            let line = strip_comment(raw).trim();
            if let Some(name) = header(line) {
                section = name;
                toml.sections.push(section.clone());
                continue;
            }
            let Some((key, first)) = line.split_once('=') else {
                continue;
            };
            let mut value = first.trim().to_owned();
            let mut depth = depth_change(&value);
            while depth > 0 {
                let Some(next) = lines.get(at) else { break };
                at = at.saturating_add(1);
                let next = strip_comment(next).trim();
                depth = depth.saturating_add(depth_change(next));
                value.push(' ');
                value.push_str(next);
            }
            let key = key.trim().trim_matches('"').to_owned();
            toml.entries.push(Entry {
                section: section.clone(),
                key,
                value,
            });
        }
        toml
    }

    /// Whether a section header with exactly this name exists.
    #[must_use]
    pub fn has_section(&self, name: &str) -> bool {
        self.sections.iter().any(|s| s == name)
    }

    /// The value of a key in a section.
    #[must_use]
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.section == section && e.key == key)
            .map(|e| e.value.as_str())
    }

    /// Every entry, in file order.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entries of one section.
    pub fn in_section<'a>(&'a self, section: &'a str) -> impl Iterator<Item = &'a Entry> {
        self.entries.iter().filter(move |e| e.section == section)
    }
}

fn header(line: &str) -> Option<String> {
    if line.starts_with('[') && line.ends_with(']') {
        Some(line.trim_matches(['[', ']']).trim().to_owned())
    } else {
        None
    }
}

fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (at, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return line.get(..at).unwrap_or(line),
            _ => {}
        }
    }
    line
}

fn depth_change(text: &str) -> i32 {
    let mut quoted = false;
    let mut depth: i32 = 0;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '[' | '{' if !quoted => depth = depth.saturating_add(1),
            ']' | '}' if !quoted => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# comment
[workspace]
members = ["a", "b"] # trailing
resolver = "3"

[workspace.lints.rust]
unsafe_code = "forbid"

[dependencies]
serde = { version = "1", features = [
    "derive",
] }
time = "=0.1.45"
"#;

    #[test]
    fn sections_and_keys_are_found() {
        let toml = Toml::parse(SAMPLE);
        assert!(toml.has_section("workspace"));
        assert!(toml.has_section("workspace.lints.rust"));
        assert!(!toml.has_section("package"));
        assert_eq!(toml.get("workspace", "resolver"), Some("\"3\""));
        assert_eq!(
            toml.get("workspace.lints.rust", "unsafe_code"),
            Some("\"forbid\"")
        );
        assert_eq!(toml.get("workspace", "missing"), None);
    }

    #[test]
    fn comments_are_dropped_and_multi_line_values_are_joined() {
        let toml = Toml::parse(SAMPLE);
        assert_eq!(toml.get("workspace", "members"), Some("[\"a\", \"b\"]"));
        let serde = toml.get("dependencies", "serde").unwrap();
        assert!(serde.contains("derive"));
        assert_eq!(toml.get("dependencies", "time"), Some("\"=0.1.45\""));
        assert_eq!(toml.in_section("dependencies").count(), 2);
    }
}
