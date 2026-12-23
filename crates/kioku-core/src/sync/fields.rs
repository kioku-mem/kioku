//! Reading the fields of a line of a package: what is missing or of another type is a refusal that names the line.

use crate::error::{Error, Result};
use crate::sync::json::{Map, Value};

/// The fields of one object of a line.
pub(crate) struct Fields<'a> {
    map: &'a Map,
    line: usize,
}

/// The refusal of a line that cannot be read.
pub(crate) fn bad_line(line: usize, why: &str) -> Error {
    Error::Refused(format!(
        "line {line} of the package cannot be read: {why}; nothing was imported"
    ))
}

impl<'a> Fields<'a> {
    /// The fields of a value, which has to be an object.
    pub(crate) fn of(value: &'a Value, line: usize) -> Result<Self> {
        value
            .as_object()
            .map(|map| Self { map, line })
            .ok_or_else(|| bad_line(line, "it is not an object"))
    }

    /// The refusal of the line for this reason.
    pub(crate) fn bad(&self, why: &str) -> Error {
        bad_line(self.line, why)
    }

    /// The refusal of a field that is missing or has a value it cannot have.
    pub(crate) fn wrong(&self, name: &str) -> Error {
        self.bad(&format!("the field {name} is missing or wrong"))
    }

    /// Any value; null when the field is missing.
    pub(crate) fn any(&self, name: &str) -> &'a Value {
        self.map.get(name).unwrap_or(&Value::Null)
    }

    /// A text that has to be there.
    pub(crate) fn text(&self, name: &str) -> Result<&'a str> {
        self.any(name).as_str().ok_or_else(|| self.wrong(name))
    }

    /// A text, or nothing.
    pub(crate) fn maybe(&self, name: &str) -> Result<Option<&'a str>> {
        match self.any(name) {
            Value::Null => Ok(None),
            Value::String(text) => Ok(Some(text)),
            _ => Err(self.wrong(name)),
        }
    }

    /// Every field, with its name.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (&'a String, &'a Value)> {
        self.map.iter()
    }

    /// A whole number that has to be there.
    pub(crate) fn number(&self, name: &str) -> Result<i64> {
        self.any(name).as_i64().ok_or_else(|| self.wrong(name))
    }

    /// The values of a list that has to be there.
    pub(crate) fn list(&self, name: &str) -> Result<&'a [Value]> {
        self.any(name).as_array().ok_or_else(|| self.wrong(name))
    }

    /// The texts of a list that has to be there.
    pub(crate) fn texts(&self, name: &str) -> Result<Vec<&'a str>> {
        self.list(name)?
            .iter()
            .map(|value| value.as_str().ok_or_else(|| self.wrong(name)))
            .collect()
    }

    /// The texts of a list where some may be null.
    pub(crate) fn maybe_texts(&self, name: &str) -> Result<Vec<Option<&'a str>>> {
        self.list(name)?
            .iter()
            .map(|value| match value {
                Value::Null => Ok(None),
                Value::String(text) => Ok(Some(text.as_str())),
                _ => Err(self.wrong(name)),
            })
            .collect()
    }
}
