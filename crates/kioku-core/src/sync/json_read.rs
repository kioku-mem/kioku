//! Reading the JSON of a package: one value, with nothing in it that a package does not have.

use crate::sync::json::{Map, Value, is_special};

/// How deep a value may be; a package goes down to a handful.
const MAX_DEPTH: usize = 16;
/// The first code of the ones that start a pair, and the first of the ones that end it.
const HIGH: u32 = 0xD800;
const LOW: u32 = 0xDC00;
/// How many codes end a pair.
const PAIRED: u32 = 0x400;

/// What is left to read of a text.
struct Reader<'a> {
    rest: &'a str,
}

type Read<T> = Result<T, &'static str>;

impl Reader<'_> {
    fn blanks(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\n', '\r']);
    }

    /// Takes `word` when it is next, after the blanks.
    fn takes(&mut self, word: &str) -> bool {
        self.blanks();
        let after = self.rest.strip_prefix(word);
        self.rest = after.unwrap_or(self.rest);
        after.is_some()
    }

    fn letter(&mut self) -> Read<char> {
        let mut letters = self.rest.chars();
        let letter = letters.next().ok_or("a text does not end")?;
        self.rest = letters.as_str();
        Ok(letter)
    }

    /// The four hexadecimal digits of an escape.
    fn code(&mut self) -> Read<u32> {
        let (digits, rest) = self.rest.split_at_checked(4).ok_or("a bad escape")?;
        self.rest = rest;
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("a bad escape");
        }
        u32::from_str_radix(digits, 16).map_err(|_| "a bad escape")
    }

    /// The letter of an escape of a code, which may need a second one.
    fn coded(&mut self) -> Read<char> {
        let first = self.code()?;
        if !(HIGH..LOW).contains(&first) {
            return char::from_u32(first).ok_or("half of a letter");
        }
        self.rest = self.rest.strip_prefix("\\u").ok_or("half of a letter")?;
        let second = self.code()?.checked_sub(LOW).filter(|low| *low < PAIRED);
        second
            .map(|low| {
                first
                    .saturating_sub(HIGH)
                    .saturating_mul(PAIRED)
                    .saturating_add(low)
                    .saturating_add(0x1_0000)
            })
            .and_then(char::from_u32)
            .ok_or("half of a letter")
    }

    fn escape(&mut self) -> Read<char> {
        match self.letter()? {
            same @ ('"' | '\\' | '/') => Ok(same),
            'b' => Ok('\u{8}'),
            'f' => Ok('\u{c}'),
            'n' => Ok('\n'),
            'r' => Ok('\r'),
            't' => Ok('\t'),
            'u' => self.coded(),
            _ => Err("a bad escape"),
        }
    }

    /// The rest of a text whose first quote was taken.
    fn text(&mut self) -> Read<String> {
        let mut text = String::new();
        loop {
            let at = self.rest.find(is_special).ok_or("a text does not end")?;
            let (before, from) = self.rest.split_at(at);
            text.push_str(before);
            self.rest = from;
            match self.letter()? {
                '"' => return Ok(text),
                '\\' => text.push(self.escape()?),
                _ => return Err("a control character inside a text"),
            }
        }
    }

    fn number(&mut self) -> Read<Value> {
        let end = self
            .rest
            .find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'))
            .unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        let digits = word.strip_prefix('-').unwrap_or(word);
        if !digits.starts_with(|c: char| c.is_ascii_digit())
            || (digits.len() > 1 && digits.starts_with('0'))
        {
            return Err("a value that a package does not have");
        }
        word.parse()
            .map(Value::Number)
            .map_err(|_| "a number that is not whole or is too big")
    }

    fn value(&mut self, depth: usize) -> Read<Value> {
        let deeper = depth
            .checked_sub(1)
            .ok_or("too many values inside others")?;
        if self.takes("null") {
            Ok(Value::Null)
        } else if self.takes("\"") {
            self.text().map(Value::String)
        } else if self.takes("[") {
            self.list(deeper)
        } else if self.takes("{") {
            self.object(deeper)
        } else {
            self.number()
        }
    }

    fn list(&mut self, deeper: usize) -> Read<Value> {
        let mut list = Vec::new();
        if self.takes("]") {
            return Ok(Value::Array(list));
        }
        loop {
            list.push(self.value(deeper)?);
            if self.takes("]") {
                return Ok(Value::Array(list));
            }
            if !self.takes(",") {
                return Err("a list that does not go on");
            }
        }
    }

    fn object(&mut self, deeper: usize) -> Read<Value> {
        let mut map = Map::default();
        if self.takes("}") {
            return Ok(Value::Object(map));
        }
        loop {
            if !self.takes("\"") {
                return Err("a field without a name");
            }
            let name = self.text()?;
            if !self.takes(":") {
                return Err("a field without a value");
            }
            if map.get(&name).is_some() {
                return Err("a field that is there twice");
            }
            map.insert(name, self.value(deeper)?);
            if self.takes("}") {
                return Ok(Value::Object(map));
            }
            if !self.takes(",") {
                return Err("an object that does not go on");
            }
        }
    }
}

/// Reads a text that is one value and nothing more.
pub(crate) fn parse(text: &str) -> Result<Value, &'static str> {
    let mut reader = Reader { rest: text };
    let value = reader.value(MAX_DEPTH)?;
    reader.blanks();
    if reader.rest.is_empty() {
        Ok(value)
    } else {
        Err("something after the end")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::json::json;

    // what is written is read as it was, whatever its letters.
    #[test]
    fn a_value_is_read_as_it_was_written() {
        let text = "a \"quoted\" \\ line\nand\ttab \u{1} \u{7f} \u{e9} \u{1f600} \u{2028}";
        let value = json!({
            "text": text,
            "none": None::<String>,
            "numbers": [i64::MIN, 0, i64::MAX],
            "inside": json!({ "list": Vec::<String>::new() }),
        });
        let written = value.to_string();
        assert!(!written.contains('\n'), "{written}");
        assert_eq!(parse(&written), Ok(value));
    }

    #[test]
    fn the_bytes_are_the_ones_of_always() {
        let value = json!({ "b": "x\u{1}\"\n", "a": json!([1_i64, Value::Null, "\u{e9}"]) });
        assert_eq!(
            value.to_string(),
            "{\"b\":\"x\\u0001\\\"\\n\",\"a\":[1,null,\"\u{e9}\"]}"
        );
    }

    #[test]
    fn the_escapes_of_another_writer_are_read() {
        let read = parse(r#" { "a" : "\u00e9\ud83d\ude00\/\b" , "b" : [ -5 ] } "#);
        let wanted = json!({ "a": "\u{e9}\u{1f600}/\u{8}", "b": [-5_i64] });
        assert_eq!(read, Ok(wanted));
    }

    #[test]
    fn what_is_not_a_value_is_refused() {
        for text in [
            "",
            " ",
            "{",
            "[",
            "[1",
            "[1,",
            "[1,]",
            "{\"a\"",
            "{\"a\":",
            "{\"a\":1",
            "{\"a\":1,}",
            "{a:1}",
            "\"a",
            "\"\\",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\u+123\"",
            "\"\\ud800\"",
            "\"\\ud800\\u0041\"",
            "\"\\udc00\"",
            "\"a\nb\"",
            "1.5",
            "1e3",
            "+1",
            "-",
            "01",
            "-01",
            "99999999999999999999",
            "true",
            "nul",
            "nullx",
            "1 2",
            "{} {}",
            "{\"a\":1,\"a\":2}",
        ] {
            assert!(parse(text).is_err(), "{text:?} was read");
        }
        let deep = "[".repeat(100_000);
        assert!(parse(&deep).is_err());
    }
}
