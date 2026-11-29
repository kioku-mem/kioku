//! Reads the arguments of a call closed: only `args` and `input`, of the right types, and nothing else.

use rmcp::model::JsonObject;
use serde_json::Value;
use std::fmt::Write;

/// The second line of every refusal for arguments written wrong: the good form.
pub const HINT: &str = r#"call the tool with {"args": ["list"]} or with {"args": ["jot", "-"], "input": "text"}; args is a list of text words and input is a text"#;

/// What a call asks: the words of the command and the text its body reads when the body is `-`.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    /// The words of the command, without the word `kioku`.
    pub args: Vec<String>,
    /// The text that the command reads from its input.
    pub input: Option<String>,
}

/// A text with the double quote, the bar and everything that is not printable ASCII written as an escape, so that a
/// name written by a person cannot fake a line, a hint or a control sequence.
fn escaped(name: &str) -> String {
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

/// Reads the arguments of a call. A refusal is the cause, in one line of plain English and ASCII.
///
/// # Errors
///
/// The cause when the arguments are missing, hold a field that is not `args` or `input`, or hold a field of the
/// wrong type. A null `input` is the same as no `input`.
pub fn read(arguments: Option<&JsonObject>) -> Result<Request, String> {
    let Some(map) = arguments else {
        return Err("the call has no arguments".to_owned());
    };
    if let Some(name) = map
        .keys()
        .find(|key| !matches!(key.as_str(), "args" | "input"))
    {
        return Err(format!("the field \"{}\" is not allowed", escaped(name)));
    }
    let Some(list) = map.get("args") else {
        return Err("the field args is missing".to_owned());
    };
    let Value::Array(items) = list else {
        return Err("args must be a list of text words".to_owned());
    };
    let mut args = Vec::with_capacity(items.len());
    for item in items {
        let Value::String(word) = item else {
            return Err("every word of args must be a text".to_owned());
        };
        args.push(word.clone());
    }
    let input = match map.get("input") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => return Err("input must be a text".to_owned()),
    };
    Ok(Request { args, input })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(value: &Value) -> Option<&JsonObject> {
        value.as_object()
    }

    #[test]
    fn a_name_is_written_with_every_odd_letter_escaped() {
        assert_eq!(escaped("a\nb"), "a\\u{a}b");
        assert_eq!(escaped("a\rb"), "a\\u{d}b");
        assert_eq!(escaped("a\u{1b}[2J"), "a\\u{1b}[2J");
        assert_eq!(escaped("a\\n"), "a\\\\n");
        assert_eq!(escaped("say \"x\""), "say \\\"x\\\"");
        assert_eq!(escaped("\u{f1}\u{65e5}"), "\\u{f1}\\u{65e5}");
        assert!(escaped("\u{7f}\u{0}").is_ascii());
    }

    #[test]
    fn only_args_and_input_of_the_right_types_are_read() {
        let good = json!({"args": ["jot", "x"], "input": "text"});
        let read_good = read(object(&good));
        assert_eq!(
            read_good,
            Ok(Request {
                args: vec!["jot".to_owned(), "x".to_owned()],
                input: Some("text".to_owned())
            })
        );
        let null = json!({"args": [], "input": null});
        assert_eq!(
            read(object(&null)),
            Ok(Request {
                args: Vec::new(),
                input: None
            })
        );
        for bad in [
            json!({"args": ["jot"], "extra": 1}),
            json!({"args": "jot"}),
            json!({"args": [1]}),
            json!({"args": [["jot"]]}),
            json!({"args": null}),
            json!({"input": "x"}),
            json!({"args": ["jot", "-"], "input": 5}),
        ] {
            assert!(read(object(&bad)).is_err(), "{bad}");
        }
        assert!(read(None).is_err());
    }
}
