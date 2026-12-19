//! What a command line knows as it is read: the folder it works in and the variables it has set, and how a word turns
//! into a path.

use super::words::{Part, Quoting, Word};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// The characters a word may not have, after its variables are given their values, to be taken for a path.
#[cfg(unix)]
const NOT_IN_A_PATH: &str = " \t\n\"'`(){};<>|&*?[]$\\";
#[cfg(not(unix))]
const NOT_IN_A_PATH: &str = " \t\n\"'`(){};<>|&*?[]$";

/// The folder and the variables of a command line, as the commands before one leave them.
pub(super) struct Scope<'a> {
    /// The folder the next command works in; `None` when it is not known.
    pub(super) dir: Option<PathBuf>,
    vars: BTreeMap<String, Option<String>>,
    lookup: &'a dyn Fn(&str) -> Option<String>,
}

impl<'a> Scope<'a> {
    /// A scope in `dir`, with `lookup` giving the variables of the environment.
    pub(super) fn new(dir: Option<PathBuf>, lookup: &'a dyn Fn(&str) -> Option<String>) -> Self {
        Self {
            dir,
            vars: BTreeMap::new(),
            lookup,
        }
    }

    /// Sets a variable; `None` says that it was set to something that is not known.
    pub(super) fn assign(&mut self, name: &str, value: Option<String>) {
        self.vars.insert(name.to_owned(), value);
    }

    fn value(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(value) => value.clone(),
            None => (self.lookup)(name),
        }
    }

    /// The text of a word once `~` and the variables have their values; `None` when one of them is not known or the
    /// word holds a substitution.
    pub(super) fn expand(&self, word: &Word) -> Option<String> {
        let mut out = String::new();
        for (index, part) in word.parts.iter().enumerate() {
            match part {
                Part::Literal(text) => out.push_str(text),
                Part::Substitution { .. } => return None,
                Part::Open(text) => {
                    let tilde = index == 0 && word.quoting != Quoting::Double;
                    self.expand_open(text, tilde, &mut out)?;
                }
            }
        }
        Some(out)
    }

    fn expand_open(&self, text: &str, tilde: bool, out: &mut String) -> Option<()> {
        let mut rest = text;
        if tilde
            && (rest == "~" || rest.starts_with("~/") || (cfg!(windows) && rest.starts_with("~\\")))
        {
            let home = (self.lookup)(kioku_core::platform::USER_HOME_VAR)
                .or_else(|| (self.lookup)("HOME"))?;
            out.push_str(&home);
            rest = rest.strip_prefix('~')?;
        }
        while let Some(at) = rest.find('$') {
            out.push_str(rest.get(..at)?);
            let after = rest.get(at.saturating_add(1)..)?;
            if let Some((name, tail)) = variable(after) {
                out.push_str(&self.value(name)?);
                rest = tail;
            } else {
                out.push('$');
                rest = after;
            }
        }
        out.push_str(rest);
        Some(())
    }

    /// The path a word names, from the folder of the scope.
    pub(super) fn path(&self, word: &Word) -> Option<PathBuf> {
        self.path_from(self.dir.as_deref(), word)
    }

    /// The path a word names, from `base` when it is not absolute.
    pub(super) fn path_from(&self, base: Option<&Path>, word: &Word) -> Option<PathBuf> {
        let expanded = self.expand(word)?;
        let text = if cfg!(windows) {
            expanded.strip_prefix(r"\\?\").unwrap_or(&expanded)
        } else {
            expanded.as_str()
        };
        if text.is_empty() || text.starts_with('=') || text.contains(|c| NOT_IN_A_PATH.contains(c))
        {
            return None;
        }
        let absolute = text.starts_with('/')
            || (cfg!(windows)
                && matches!(
                    text.as_bytes(),
                    [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic()
                ));
        let path = if absolute {
            clean(Path::new(text))
        } else {
            clean(&base?.join(text))
        };
        (!path.starts_with("/dev")).then_some(path)
    }

    /// What `cd` does to the folder: the folder it names, or none known when it is `-` or cannot be read.
    pub(super) fn change_dir(&mut self, args: &[Word]) {
        let mut args = args.iter().skip_while(|word| {
            word.text()
                .is_some_and(|text| matches!(text.as_str(), "-P" | "-L" | "-e" | "--"))
        });
        let next = match args.next() {
            None => Some(Word::tilde()),
            Some(word) if word.text().as_deref() == Some("-") => None,
            Some(word) => Some(word.clone()),
        };
        self.dir = next.and_then(|word| self.path(&word));
    }
}

/// The variable at the start of `text`, which comes after a `$`: its name and what follows it.
fn variable(text: &str) -> Option<(&str, &str)> {
    if let Some(inside) = text.strip_prefix('{') {
        let (name, tail) = inside.split_once('}')?;
        return is_name(name).then_some((name, tail));
    }
    let length = text
        .char_indices()
        .take_while(|(at, c)| {
            c.is_ascii_alphabetic() || *c == '_' || (*at > 0 && c.is_ascii_digit())
        })
        .count();
    let name = text.get(..length)?;
    (!name.is_empty()).then(|| (name, text.get(length..).unwrap_or_default()))
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The path with its `.` and `..` parts taken out, without looking at the disk.
pub(crate) fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() && !path.has_root() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}
