//! Reading what a person writes to name a thing, in two layers that every command of the map shares.
//!
//! The lower layer reads `<name>[:<kind>]`: the text behind the last `:` that is not the first letter is always a kind, and
//! it has to be one of the list; the name has no control character, has 1 to 200 letters and has a plain form that is not
//! empty and has at most 200 letters. The upper layer first takes `@<drawer>` off the end, and only the commands that write
//! use it: for the commands that read, a name with an `@` is a name.
//!
//! Both layers read without the spaces at the edges: the whole text first, then each of its parts. A control character is
//! looked for before that, in the text as it was written, and the letters are counted on what is left.

use crate::error::{Error, Result};
use crate::map_lists::THING_KINDS;
use crate::map_plain::plain;
use crate::render::escape_line;

/// The most letters that a name, an alias and a plain form have.
pub const MAX_NAME_LETTERS: usize = 200;

/// A name as the lower layer reads it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThingName {
    /// The name as it was written, with no space at the edges.
    pub name: String,
    /// Its plain form, which is what two names are compared by.
    pub plain: String,
    /// The kind, when one was written.
    pub kind: Option<&'static str>,
}

/// A name as the upper layer reads it: the name, and the drawer when one was written with `@`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThingRef {
    /// The name and its kind.
    pub thing: ThingName,
    /// The drawer as it was written, an id or an alias of a drawer; it is not checked here.
    pub drawer: Option<String>,
}

/// An alias as it is given: another name for a thing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AliasSpec {
    /// The other name, as it was written.
    pub alias: String,
    /// Its plain form.
    pub plain: String,
    /// The thing it names.
    pub target: ThingRef,
}

pub(crate) fn control_free(text: &str, what: &str) -> Result<()> {
    if text.chars().any(char::is_control) {
        return Err(Error::Usage(format!(
            "a {what} cannot hold a control character (a line break, a tab...): {}",
            escape_line(text)
        )));
    }
    Ok(())
}

/// Checks a name or an alias that is already free of control characters, and gives its plain form.
fn form(name: &str, what: &str) -> Result<String> {
    if name.is_empty() {
        return Err(Error::Usage(format!("a {what} needs a name")));
    }
    if name.chars().count() > MAX_NAME_LETTERS {
        return Err(Error::Usage(format!(
            "a {what} has at most {MAX_NAME_LETTERS} letters"
        )));
    }
    let form = plain(name);
    if form.is_empty() {
        return Err(Error::Usage(format!(
            "a {what} needs something besides quotes and spaces: {}",
            escape_line(name)
        )));
    }
    if form.chars().count() > MAX_NAME_LETTERS {
        return Err(Error::Usage(format!(
            "the plain form of a {what} (without capitals, accents or quotes) has at most {MAX_NAME_LETTERS} letters"
        )));
    }
    Ok(form)
}

/// The kinds of a thing, in a line.
#[must_use]
pub fn kind_list() -> String {
    THING_KINDS
        .iter()
        .map(|entry| entry.value)
        .collect::<Vec<_>>()
        .join(", ")
}

fn listed_kind(written: &str) -> Result<&'static str> {
    if written.is_empty() {
        return Err(Error::Usage(format!(
            "a kind is missing after ':'; the kinds are: {}",
            kind_list()
        )));
    }
    THING_KINDS
        .iter()
        .map(|entry| entry.value)
        .find(|value| *value == written)
        .ok_or_else(|| {
            Error::Usage(format!(
                "'{}' is not a kind of thing; the kinds are: {}",
                escape_line(written),
                kind_list()
            ))
        })
}

/// The lower layer: reads `<name>[:<kind>]`.
///
/// # Errors
/// Returns a usage error for a control character, an empty or too long name, a plain form that is empty or too long, and a
/// kind that is empty or is not in the list of kinds.
pub fn read_name(text: &str) -> Result<ThingName> {
    control_free(text, "thing")?;
    let text = text.trim();
    let (name, kind) = match text.rfind(':').filter(|at| *at > 0) {
        Some(at) => {
            let (name, tail) = text.split_at(at);
            (name, Some(listed_kind(tail.get(1..).unwrap_or("").trim())?))
        }
        None => (text, None),
    };
    let name = name.trim();
    let plain = form(name, "thing")?;
    Ok(ThingName {
        name: name.to_owned(),
        plain,
        kind,
    })
}

/// Takes the drawer off the end of a name: what follows the last `@` that is not the first letter. A name that starts with
/// `@` has no drawer.
#[must_use]
pub fn split_drawer(text: &str) -> (&str, Option<&str>) {
    match text.rfind('@').filter(|at| *at > 0) {
        Some(at) => (
            text.get(..at).unwrap_or(text),
            Some(text.get(at.saturating_add(1)..).unwrap_or("")),
        ),
        None => (text, None),
    }
}

/// The upper layer: reads `<name>[:<kind>][@<drawer>]`.
///
/// # Errors
/// The errors of `read_name`.
pub fn read_ref(text: &str) -> Result<ThingRef> {
    control_free(text, "thing")?;
    let (rest, drawer) = split_drawer(text.trim());
    Ok(ThingRef {
        thing: read_name(rest)?,
        drawer: drawer.map(|written| written.trim().to_owned()),
    })
}

const ALIAS_USAGE: &str = "an alias is written \"<other name> = <thing>\", with both parts";

/// Reads `<other name> = <thing>`; the thing is read as `read_ref` reads it.
///
/// # Errors
/// Returns a usage error when there is no `=` or a part is empty, and the errors of `read_ref` for the thing and of the
/// form of a name for the other name.
pub fn read_alias(text: &str) -> Result<AliasSpec> {
    control_free(text, "alias")?;
    let (other, thing) = text
        .split_once('=')
        .ok_or_else(|| Error::Usage(ALIAS_USAGE.to_owned()))?;
    let (other, thing) = (other.trim(), thing.trim());
    if other.is_empty() || thing.is_empty() {
        return Err(Error::Usage(ALIAS_USAGE.to_owned()));
    }
    let plain = form(other, "alias")?;
    Ok(AliasSpec {
        alias: other.to_owned(),
        plain,
        target: read_ref(thing)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_colon_that_is_not_the_first_letter_opens_the_kind() {
        let read = read_name("a:b:machine").map(|name| (name.name, name.kind));
        assert_eq!(read.ok(), Some(("a:b".to_owned(), Some("machine"))));
        assert_eq!(
            read_name(":machine").map(|name| name.name).ok().as_deref(),
            Some(":machine")
        );
    }

    #[test]
    fn the_drawer_is_what_follows_the_last_at_that_is_not_the_first_letter() {
        let joined = format!("x:site{}yard", '@');
        assert_eq!(split_drawer(&joined), ("x:site", Some("yard")));
        assert_eq!(split_drawer("@acme"), ("@acme", None));
        let twice = format!("a{0}b{0}c", '@');
        assert_eq!(
            split_drawer(&twice),
            (format!("a{}b", '@').as_str(), Some("c"))
        );
        assert_eq!(split_drawer("a@"), ("a", Some("")));
    }
}
