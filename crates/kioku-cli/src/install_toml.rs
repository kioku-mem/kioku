//! The block of Kioku in a file of TOML: the server for assistants of Codex in `[mcp_servers.kioku]`, between two lines that
//! mark it, at the end of the file. Kioku has no reader of TOML: it never reads the rest of the file nor writes it again. It
//! finds the block by its two lines, and a file where it cannot be sure of them (a string of many lines left open, a block
//! that is broken, a server `kioku` outside the block) stops the run. A switch of the memory of a tool is one line of a
//! table, `key = true`, whose word the installer turns to `false` and uninstall turns back.

use crate::install_file::Verdict;
use crate::install_sha::{of_bytes, of_value};
use crate::install_stale::cause;
use crate::sync_edit::Edit;
use crate::uninstall_manifest::Entry;
use serde_json::{Value, json};
use std::fmt::Write;
use std::ops::Range;

/// The line that opens the block.
const BEGIN: &str = "# kioku-managed begin";
/// The line that closes the block.
const END: &str = "# kioku-managed end";
/// Where the block puts the server, as the manifest names it.
pub(crate) const PLACE: &str = "mcp_servers.kioku";
/// What a file says when Kioku cannot be sure where its block is.
const ODD: &str = "is a file of TOML in a form that Kioku does not understand: a string of many lines that is not closed, or a block of Kioku that is broken";
/// What a file says when it has a server `kioku` that the installer did not put.
const THEIRS: &str = "already has a server kioku that is not from this installer";
/// What a file says when its block is not the one that the installer wrote.
const EDITED: &str = "has a block of Kioku that was edited by hand";

/// A value of the block: a text, or a list of texts. A text of JSON is a basic string of TOML too.
fn value(found: &Value) -> Option<String> {
    match found {
        Value::String(_) => Some(found.to_string()),
        Value::Array(items) => {
            let texts: Option<Vec<String>> = items
                .iter()
                .map(|item| item.as_str().map(|_| item.to_string()))
                .collect();
            Some(format!("[{}]", texts?.join(", ")))
        }
        _ => None,
    }
}

/// A name of a key: bare when TOML lets it be, else quoted.
fn key(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter == '-');
    if bare {
        name.to_owned()
    } else {
        Value::String(name.to_owned()).to_string()
    }
}

/// The block of the server, with its command, its arguments and its environment; none when the server has another form.
pub(crate) fn block(server: &Value) -> Option<String> {
    let mut text = format!("{BEGIN}\n[{PLACE}]\n");
    for name in ["command", "args"] {
        writeln!(text, "{name} = {}", value(server.get(name)?)?).ok();
    }
    writeln!(text, "[{PLACE}.env]").ok();
    for (name, inside) in server.get("env")?.as_object()? {
        writeln!(text, "{} = {}", key(name), value(inside)?).ok();
    }
    writeln!(text, "{END}").ok();
    Some(text)
}

/// Where the block is in `text`, with the line break of its last line; none when the file has no block.
///
/// # Errors
/// Returns the cause when the file has a string of many lines that is not closed, a broken block, or the server outside it.
pub(crate) fn find(text: &str) -> Result<Option<Range<usize>>, String> {
    let odd = |mark: &str| text.matches(mark).count() % 2 == 1;
    if odd("'''") || odd("\"\"\"") {
        return Err(ODD.to_owned());
    }
    let (mut start, mut found, mut at) = (None, None, 0_usize);
    for line in text.split_inclusive('\n') {
        match line.trim() {
            BEGIN if start.is_some() || found.is_some() => return Err(ODD.to_owned()),
            BEGIN => start = Some(at),
            END => {
                let from = start.take().ok_or_else(|| ODD.to_owned())?;
                found = Some(from..at.saturating_add(line.len()));
            }
            other if start.is_none() && other.contains(PLACE) => return Err(THEIRS.to_owned()),
            _ => {}
        }
        at = at.saturating_add(line.len());
    }
    if start.is_some() {
        return Err(ODD.to_owned());
    }
    Ok(found)
}

/// `old` with `block`: in the place of the block that is there, or at the end, on a line of its own.
pub(crate) fn with(old: &str, at: Option<Range<usize>>, block: &str) -> String {
    let mut text = old.to_owned();
    if let Some(range) = at {
        text.replace_range(range, block);
    } else {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(block);
    }
    text
}

/// `old` without what is at `range`.
pub(crate) fn without(old: &str, range: Range<usize>) -> String {
    let mut text = old.to_owned();
    text.replace_range(range, "");
    text
}

/// The entry of the manifest for the block.
pub(crate) fn mark(block: &str) -> Value {
    json!({"place": PLACE, "kind": "block", "sha256": of_bytes(block.as_bytes()), "pre_existing": false})
}

/// The verdict of a file that holds `found` (none when it is not there or is empty) and what it adds. `known` are the
/// fingerprints of the entries that the manifest has of the file.
pub(crate) fn judge(
    (block, off): (Option<&str>, Option<Switch>),
    found: Option<&[u8]>,
    known: &[String],
) -> (Verdict, Vec<String>) {
    let mut added = Vec::new();
    let Some(bytes) = found else {
        let Some(_) = block else {
            return (Verdict::Unchanged, added);
        };
        added.push(format!("block {PLACE}"));
        return (Verdict::Create, added);
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return (Verdict::Refused("is not text".to_owned()), added);
    };
    let at = match find(text) {
        Err(why) => return (Verdict::Manual(why), added),
        Ok(at) => at,
    };
    if let Some(block) = block {
        match at.and_then(|range| text.get(range)) {
            None => added.push(format!("block {PLACE}")),
            Some(held) if held == block => {}
            Some(held) if known.contains(&of_bytes(held.as_bytes())) => {
                return (Verdict::Refused(cause(1)), Vec::new());
            }
            Some(_) => return (Verdict::Manual(EDITED.to_owned()), Vec::new()),
        }
    }
    if let Some(switch) = off.filter(|switch| value_at(text, *switch, true).is_some()) {
        added.push(format!("off {}.{}", switch.0, switch.1));
    }
    let verdict = if added.is_empty() {
        Verdict::Unchanged
    } else {
        Verdict::Update
    };
    (verdict, added)
}

/// A key of a table of TOML that is true when a memory is on: the name of the table and the name of the key.
pub(crate) type Switch = (&'static str, &'static str);

/// Where the word `true` (or `false`, when `on` is false) of the line of `key` in the table `[table]` of `text` is. Only a
/// line with the bare key, the sign and the word, and nothing after it but a comment, counts.
fn value_at(text: &str, (table, key): (&str, &str), on: bool) -> Option<Range<usize>> {
    let (header, word) = (format!("[{table}]"), if on { "true" } else { "false" });
    let (mut inside, mut at) = (false, 0_usize);
    for line in text.split_inclusive('\n') {
        let bare = line.trim();
        if bare.starts_with('[') {
            inside = bare == header;
        } else if inside {
            let value = bare
                .strip_prefix(key)
                .and_then(|rest| rest.trim_start().strip_prefix('='))
                .map(str::trim_start);
            let after = value.and_then(|value| value.strip_prefix(word));
            if let (Some(value), Some(after)) = (value, after.map(str::trim_start))
                && (after.is_empty() || after.starts_with('#'))
            {
                let lead = line.len().saturating_sub(line.trim_start().len());
                let start = at
                    .saturating_add(lead)
                    .saturating_add(bare.len().saturating_sub(value.len()));
                return Some(start..start.saturating_add(word.len()));
            }
        }
        at = at.saturating_add(line.len());
    }
    None
}

/// `text` with the switch turned from `on` to the other word; none when its line does not hold `on`.
pub(crate) fn turn(text: &str, switch: (&str, &str), on: bool) -> Option<String> {
    let range = value_at(text, switch, on)?;
    let mut turned = text.to_owned();
    turned.replace_range(range, if on { "false" } else { "true" });
    Some(turned)
}

/// The entry of the manifest for a switch that the install turned off: it was true.
pub(crate) fn off_mark((table, key): Switch) -> Value {
    json!({"place": format!("{table}.{key}"), "kind": "off", "sha256": of_value(&json!(false)), "pre_existing": false, "was": true})
}

/// What `kioku admin sync` does with the block: it writes it again when it is the one of the manifest or is not there, and
/// leaves it when the user edited it.
///
/// # Errors
/// Returns the cause when the file is not text or Kioku cannot be sure where its block is.
pub(crate) fn again(
    block: &str,
    found: Option<&[u8]>,
    entry: Option<&Entry>,
) -> Result<Edit, String> {
    let mut edit = Edit::default();
    let Some(entry) = entry.filter(|entry| !entry.pre_existing) else {
        return Ok(edit);
    };
    let text = match found {
        Some(bytes) => std::str::from_utf8(bytes).map_err(|_| "is not text".to_owned())?,
        None => "",
    };
    let at = find(text)?;
    match at.clone().and_then(|range| text.get(range)) {
        None => edit.again = 1,
        Some(held) if held == block => return Ok(edit),
        Some(held) if of_bytes(held.as_bytes()) == entry.sha => edit.rewritten = 1,
        Some(_) => {
            edit.left.push(PLACE.to_owned());
            return Ok(edit);
        }
    }
    edit.bytes = Some(with(text, at, block).into_bytes());
    edit.marks = vec![mark(block)];
    Ok(edit)
}

#[cfg(test)]
mod tests {
    use super::{find, with, without};

    // the block goes after a file without a line break at the end on a line of its own, and taking it gives the file back.
    #[test]
    fn the_block_goes_at_the_end_and_comes_out_whole() -> Result<(), String> {
        let block = "# kioku-managed begin\n[mcp_servers.kioku]\n# kioku-managed end\n";
        let added = with("a = 1", None, block);
        assert_eq!(added, format!("a = 1\n{block}"));
        let range = find(&added)?.ok_or("no block")?;
        assert_eq!(without(&added, range), "a = 1\n");
        Ok(())
    }

    // a string of many lines left open, a block without its end and a server outside the block are not understood.
    #[test]
    fn a_file_that_is_not_sure_is_refused() {
        for text in [
            "a = '''\n",
            "b = \"\"\"\n",
            "# kioku-managed begin\n",
            "# kioku-managed end\n",
            "[mcp_servers.kioku]\n",
        ] {
            assert!(find(text).is_err(), "{text}");
        }
    }
}
