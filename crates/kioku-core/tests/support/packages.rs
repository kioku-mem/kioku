//! Packages of `kioku sync` written or changed by hand, for the tests of what does not come in.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::nodes::{Node, Outcome};
use crate::tasks::{self, TestResult};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

fn digest(text: &str) -> Outcome<String> {
    let mut hash = String::new();
    for byte in Sha256::digest(text) {
        write!(hash, "{byte:02x}")?;
    }
    Ok(hash)
}

/// The key of a row of this kind that says `text`.
pub fn key(kind: &str, text: &str) -> Outcome<String> {
    Ok(digest(&format!("{kind}\n{text}"))?
        .chars()
        .take(32)
        .collect())
}

/// What is between two marks of a line.
pub fn between<'a>(line: &'a str, from: &str, to: &str) -> Outcome<&'a str> {
    Ok(line
        .split_once(from)
        .and_then(|(_, rest)| rest.split_once(to))
        .map(|(found, _)| found)
        .ok_or("the line has no such mark")?)
}

/// The line of a row with the key that goes with what it says now.
pub fn keyed(line: &str) -> Outcome<String> {
    let (kind, gid) = (
        between(line, r#""t":""#, "\"")?,
        between(line, r#""g":""#, "\"")?,
    );
    let core = between(line, r#","c":"#, r#","x":"#)?;
    Ok(line.replacen(gid, &key(kind, core)?, 1))
}

/// The package with `was` as `now` in the first line that has `mark`, which must have it, and all in agreement again: the
/// key of the row and the last line, as whoever writes a package by hand can do.
pub fn edited(text: &str, mark: &str, was: &str, now: &str) -> Outcome<String> {
    changed(text, mark, |line| {
        if !line.contains(was) {
            return Err(format!("no {was} in {line}").into());
        }
        let line = line.replacen(was, now, 1);
        if line.contains(r#","g":""#) {
            keyed(&line)
        } else {
            Ok(line)
        }
    })
}

/// The package with the first line that has `mark` changed by `change`, and its last line made again.
pub fn changed(
    text: &str,
    mark: &str,
    change: impl Fn(&str) -> Outcome<String>,
) -> Outcome<String> {
    let mut lines: Vec<String> = body(text).lines().map(str::to_owned).collect();
    let line = lines
        .iter_mut()
        .find(|line| line.contains(mark))
        .ok_or("no line with that mark")?;
    *line = change(line)?;
    signed(&format!("{}\n", lines.join("\n")))
}

/// Tries to bring a package that must be refused with this cause, and checks that the house did not change.
pub fn refused(node: &mut Node, text: &str, cause: &str) -> TestResult {
    let state = |node: &Node| -> Outcome<Vec<String>> {
        let mut all = node.holds()?;
        all.extend(node.column("SELECT gid || local FROM sync_row")?);
        all.extend(node.column("SELECT node || received FROM sync_peer")?);
        all.extend(node.column("SELECT id FROM drawer")?);
        all.extend(node.column("SELECT name FROM agent")?);
        Ok(all)
    };
    let before = state(node)?;
    let Err(error) = node.store.sync_import("pat", text) else {
        return Err(format!("the package came in; it had to be refused with: {cause}").into());
    };
    let message = error.to_string();
    assert!(message.contains(cause), "wanted: {cause}\ngot: {message}");
    assert!(message.contains("nothing was imported"), "{message}");
    assert_eq!(before, state(node)?, "{cause}");
    // the rules are on again after a refusal too.
    assert!(node.sql("DELETE FROM event").is_err());
    Ok(())
}

/// Two houses, and the package with all of the first one.
pub fn sender() -> Outcome<(Node, Node, String)> {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.store.add_drawer("app", "projects/app", None)?;
    a.sql(&tasks::task("app-a1b2", "Move the queue", "ana"))?;
    a.save_in("", Some("app-a1b2"), ("Retries", "Three"))?;
    b.save("Its own", "Of b")?;
    b.store.sync_export("pat", None)?;
    let text = a.store.sync_export("pat", None)?.text;
    Ok((a, b, text))
}

/// The package with its last line made again, as somebody who writes one by hand does.
pub fn signed(body: &str) -> Outcome<String> {
    let rows = body
        .lines()
        .skip(1)
        .filter(|line| {
            !line.starts_with(r#"{"t":"drawer""#) && !line.starts_with(r#"{"t":"agent""#)
        })
        .count();
    let hash = digest(body)?;
    Ok(format!("{body}{{\"end\":{rows},\"sha256\":\"{hash}\"}}\n"))
}

pub fn body(text: &str) -> &str {
    text.trim_end()
        .rsplit_once('\n')
        .map_or("", |(body, _)| body)
}
