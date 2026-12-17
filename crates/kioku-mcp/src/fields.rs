//! The fields of a tool: their schema, and the reading of the arguments of a call closed, each value of the type its
//! field says.

use rmcp::model::JsonObject;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;

/// What a field holds.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// A text.
    Text,
    /// A whole number, also given as its digits in a text.
    Integer,
    /// True or false, also given as the text `true` or `false`.
    Boolean,
    /// A list of texts.
    Texts,
    /// A command: a list of its words, or one line split as a shell splits it.
    Line,
    /// A list of whole numbers, each also given as its digits.
    Integers,
    /// One text of a closed list.
    OneOf(&'static [&'static str]),
}

/// One field of a tool.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// The name of the field.
    pub name: &'static str,
    /// What it holds.
    pub kind: Kind,
    /// Whether a call has to give it.
    pub required: bool,
    /// What goes in it and where the value comes from.
    pub description: &'static str,
}

/// A field a call has to give.
pub const fn needed(name: &'static str, kind: Kind, description: &'static str) -> Field {
    Field {
        name,
        kind,
        required: true,
        description,
    }
}

/// A field a call may leave out.
pub const fn optional(name: &'static str, kind: Kind, description: &'static str) -> Field {
    Field {
        name,
        kind,
        required: false,
        description,
    }
}

/// The values of a call, each one read as its field says: numbers and flags as text, lists as lists of texts.
#[derive(Debug, Default)]
pub struct Values(BTreeMap<&'static str, Vec<String>>);

impl Values {
    /// The value of a field of one text, a number or one of a list; `None` when the call left it out.
    pub fn one(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.first().map(String::as_str)
    }

    /// Whether a boolean field is true.
    pub fn flag(&self, name: &str) -> bool {
        self.one(name) == Some("true")
    }

    /// The values of a field of a list, empty when the call left it out.
    pub fn list(&self, name: &str) -> &[String] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }
}

/// A text with the double quote, the backslash and everything that is not printable ASCII written as an escape, so that a
/// name or a value written by a person cannot fake a line, a hint or a control sequence.
pub fn escaped(name: &str) -> String {
    let mut out = String::new();
    for letter in name.chars() {
        match letter {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            ' '..='~' => out.push(letter),
            other => {
                write!(out, "\\u{{{:x}}}", u32::from(other)).ok();
            }
        }
    }
    out
}

/// The JSON schema of one field.
fn field_schema(field: &Field) -> Value {
    let text = json!({"type": "string"});
    let number = json!({"type": ["integer", "string"]});
    let mut schema = match field.kind {
        Kind::Text => text,
        Kind::Integer => number,
        Kind::Boolean => json!({"type": ["boolean", "string"]}),
        Kind::Texts => json!({"type": "array", "items": text}),
        Kind::Line => json!({"type": ["array", "string"], "items": text}),
        Kind::Integers => json!({"type": "array", "items": number}),
        Kind::OneOf(values) => json!({"type": "string", "enum": values}),
    };
    if let Some(map) = schema.as_object_mut() {
        map.insert("description".to_owned(), json!(field.description));
    }
    schema
}

/// The closed schema of the arguments of a tool with these fields.
pub fn schema(fields: &[Field]) -> JsonObject {
    let mut properties = Map::new();
    for field in fields {
        properties.insert(field.name.to_owned(), field_schema(field));
    }
    let mut map = JsonObject::new();
    map.insert("type".to_owned(), json!("object"));
    map.insert("properties".to_owned(), Value::Object(properties));
    let required: Vec<&str> = fields
        .iter()
        .filter(|f| f.required)
        .map(|f| f.name)
        .collect();
    if !required.is_empty() {
        map.insert("required".to_owned(), json!(required));
    }
    map.insert("additionalProperties".to_owned(), json!(false));
    map
}

/// The second line of a refusal for the fields of a tool: the tool and every field it takes.
pub fn hint(tool: &str, fields: &[Field]) -> String {
    if fields.is_empty() {
        return format!("{tool} takes no field: call it with {{}}");
    }
    let named: Vec<String> = fields
        .iter()
        .map(|field| {
            let mark = if field.required { " (required)" } else { "" };
            format!("{}{mark}", field.name)
        })
        .collect();
    format!("{tool} takes {}", named.join(", "))
}

/// The digits of a whole number given as a number or as a text of digits.
fn digits(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => number.as_u64().map(|n| n.to_string()),
        Value::String(text) if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) => {
            Some(text.clone())
        }
        _ => None,
    }
}

/// The value of one field as texts, or the cause when it is not of its kind.
fn read_one(field: &Field, value: &Value) -> Result<Vec<String>, String> {
    let name = field.name;
    let wrong = |what: &str| format!("the field {name} takes {what}");
    match (field.kind, value) {
        (Kind::Text, Value::String(text)) => Ok(vec![text.clone()]),
        (Kind::Text, _) => Err(wrong("a text")),
        (Kind::Integer, _) => digits(value)
            .map(|n| vec![n])
            .ok_or_else(|| wrong("a whole number, as 5 or \"5\"")),
        (Kind::Boolean, Value::Bool(yes)) => Ok(vec![yes.to_string()]),
        (Kind::Boolean, Value::String(text)) if text == "true" || text == "false" => {
            Ok(vec![text.clone()])
        }
        (Kind::Boolean, _) => Err(wrong("true or false")),
        (Kind::Texts | Kind::Line, Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| wrong("a list of texts")),
        (Kind::Integers, Value::Array(items)) => items
            .iter()
            .map(digits)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| wrong("a list of whole numbers")),
        (Kind::Line, Value::String(text)) => kioku_cli::tool_line::split(text),
        (Kind::Line, _) => Err(wrong("a list of words or one line")),
        (Kind::Texts, _) => Err(wrong("a list of texts")),
        (Kind::Integers, _) => Err(wrong("a list of whole numbers")),
        (Kind::OneOf(values), Value::String(text)) if values.contains(&text.as_str()) => {
            Ok(vec![text.clone()])
        }
        (Kind::OneOf(values), given) => {
            let shown = given
                .as_str()
                .map_or_else(|| given.to_string(), str::to_owned);
            Err(format!(
                "the field {name} takes {}, not \"{}\"",
                values.join(" or "),
                escaped(&shown)
            ))
        }
    }
}

/// The value given in place of a field: a number given for a text is its digits, and the rest is read as the field says.
fn read_in_place(field: &Field, value: &Value) -> Result<Vec<String>, String> {
    match (field.kind, value) {
        (Kind::Text, Value::Number(number)) => Ok(vec![number.to_string()]),
        _ => read_one(field, value),
    }
}

/// The one field of a call that the tool does not have, read as the one required field that the call leaves out, with
/// that field; `None` when every field of the call is one of the tool.
///
/// # Errors
///
/// The first field the tool does not have, when the call does not make such a pair.
fn stand_in<'a>(
    fields: &'a [Field],
    map: &'a JsonObject,
) -> Result<Option<(&'a str, &'a Field)>, String> {
    let mut strangers = map
        .keys()
        .filter(|key| !fields.iter().any(|field| field.name == key.as_str()));
    let Some(stranger) = strangers.next() else {
        return Ok(None);
    };
    let mut missing = fields
        .iter()
        .filter(|field| field.required && matches!(map.get(field.name), None | Some(Value::Null)));
    match (strangers.next(), missing.next(), missing.next()) {
        (None, Some(field), None) => Ok(Some((stranger.as_str(), field))),
        _ => Err(format!(
            "the field \"{}\" is not allowed",
            escaped(stranger)
        )),
    }
}

/// Reads the arguments of a call closed. A null value is the same as a field left out. When the call has exactly one
/// field the tool does not have and leaves out exactly one required field, the one is read as the other.
///
/// # Errors
///
/// The cause, in one line of plain ASCII, when a field is not one of the tool, a value is not of its kind or a field
/// the tool needs is missing.
pub fn read(fields: &[Field], arguments: Option<&JsonObject>) -> Result<Values, String> {
    let empty = JsonObject::new();
    let map = arguments.unwrap_or(&empty);
    let stand_in = stand_in(fields, map)?;
    let mut values = Values::default();
    for field in fields {
        let (value, given) = match (map.get(field.name), stand_in) {
            (None | Some(Value::Null), Some((name, wanted))) if wanted.name == field.name => {
                (map.get(name), Some(name))
            }
            (value, _) => (value, None),
        };
        let read = match (value, given) {
            (None | Some(Value::Null), _) if field.required => {
                return Err(format!("the field {} is missing", field.name));
            }
            (None | Some(Value::Null), _) => continue,
            (Some(value), None) => read_one(field, value)?,
            (Some(value), Some(name)) => read_in_place(field, value).map_err(|cause| {
                format!(
                    "the field \"{}\" was read as {}, and {cause}",
                    escaped(name),
                    field.name
                )
            })?,
        };
        values.0.insert(field.name, read);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELDS: [Field; 5] = [
        needed("words", Kind::Text, "the words"),
        optional("limit", Kind::Integer, "how many"),
        optional("all", Kind::Boolean, "every one"),
        optional("merge", Kind::Integers, "numbers"),
        optional("do", Kind::OneOf(&["show", "drop"]), "what"),
    ];

    fn read_json(value: &Value) -> Result<Values, String> {
        read(&FIELDS, value.as_object())
    }

    #[test]
    fn a_name_is_written_with_every_odd_letter_escaped() {
        assert_eq!(escaped("a\nb"), "a\\u{a}b");
        assert_eq!(escaped("a\u{1b}[2J"), "a\\u{1b}[2J");
        assert_eq!(escaped("say \"x\" \\"), "say \\\"x\\\" \\\\");
        assert!(escaped("\u{f1}\u{7f}\u{0}").is_ascii());
    }

    #[test]
    fn each_kind_takes_its_values_and_the_texts_that_some_clients_send() {
        let good =
            json!({"words": "a b", "limit": "5", "all": "true", "merge": [3, "4"], "do": "drop"});
        let values = read_json(&good).unwrap_or_default();
        assert_eq!(values.one("words"), Some("a b"));
        assert_eq!(values.one("limit"), Some("5"));
        assert!(values.flag("all"));
        assert_eq!(values.list("merge"), ["3", "4"]);
        assert_eq!(values.one("do"), Some("drop"));
        let plain = read_json(&json!({"words": "a", "limit": 2, "all": false, "do": null}));
        let plain = plain.unwrap_or_default();
        assert_eq!(plain.one("limit"), Some("2"));
        assert!(!plain.flag("all"));
        assert_eq!(plain.one("do"), None);
        for bad in [
            json!({}),
            json!({"words": null}),
            json!({"words": 5}),
            json!({"words": "a", "limit": "five"}),
            json!({"words": "a", "limit": -1}),
            json!({"words": "a", "limit": "-1"}),
            json!({"words": "a", "all": "yes"}),
            json!({"words": "a", "merge": ["x"]}),
            json!({"words": "a", "merge": 3}),
            json!({"words": "a", "do": "show me"}),
            json!({"words": "a", "extra": 1}),
        ] {
            assert!(read_json(&bad).is_err(), "{bad}");
        }
        assert!(read(&[], None).is_ok());
    }

    #[test]
    fn a_value_outside_the_list_says_the_values_of_the_list() {
        let refused = read_json(&json!({"words": "a", "do": "fin\nish"})).err();
        assert_eq!(
            refused.as_deref(),
            Some("the field do takes show or drop, not \"fin\\u{a}ish\"")
        );
        assert_eq!(
            hint("memory_x", &FIELDS),
            "memory_x takes words (required), limit, all, merge, do"
        );
    }
}
