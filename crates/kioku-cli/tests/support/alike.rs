//! Helpers for the tests of the stop that closing a task makes for the live steps of its work that talk about the same.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::tasks::{opened_id, refused, said, said_past_the_door};
use std::error::Error;

pub type Failing<T> = Result<T, Box<dyn Error>>;

/// What the closing task says it is for: eight words that the steps of these tests share, or not.
pub const WHY: &str = "tune the pendulum bob with brass gold leaf";
/// What a step says when it talks about something else.
pub const OTHER_WHY: &str = "planks for the scaffold platform";
/// The reason of every closing in these tests: two words that no step uses.
pub const REASON: &str = "Escapement tuned";

/// The task that closes, with the number of the memory that is its proof.
pub struct Closer {
    pub id: String,
    pub proof: i64,
}

/// Opens a task as `ana`, under `parent` when there is one, and returns its id.
pub fn open_with(
    sandbox: &Sandbox,
    parent: Option<&str>,
    why: &str,
    extra: &[&str],
    title: &str,
) -> Failing<String> {
    let mut args = vec!["open", "--why", why];
    if let Some(parent) = parent {
        args.extend(["--parent", parent]);
    }
    args.extend(extra.iter().copied());
    args.extend(["--", title]);
    Ok(opened_id(&said(sandbox, "ana", 0, &args)?))
}

/// Opens a task with nothing but a parent, a why and a title.
pub fn open(sandbox: &Sandbox, parent: Option<&str>, why: &str, title: &str) -> Failing<String> {
    open_with(sandbox, parent, why, &[], title)
}

/// Saves a memory of the kind lesson in `task`, past the door of saving, and returns its number.
pub fn keep(sandbox: &Sandbox, task: &str, title: &str, body: &str) -> Failing<i64> {
    let out = said_past_the_door(
        sandbox,
        "ana",
        &[
            "save", "--task", task, "--kind", "lesson", "--", title, body,
        ],
    )?;
    out.stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| format!("no number in {out:?}").into())
}

/// Opens the task that closes under `mother`, with the why `why` and one memory whose title is `Proof<n>`.
pub fn closer(sandbox: &Sandbox, mother: &str, n: usize, why: &str) -> Failing<Closer> {
    let id = open(sandbox, Some(mother), why, &format!("Closer{n}"))?;
    let proof = keep(
        sandbox,
        &id,
        &format!("Proof{n}"),
        &format!("Escapement{n} ticks{n} evenly{n}"),
    )?;
    Ok(Closer { id, proof })
}

/// The arguments that close `closer` as done with `reason`, then `extra`.
pub fn closing(closer: &Closer, reason: &str, extra: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["close", &closer.id, "--done", "--proof"]
        .iter()
        .map(ToString::to_string)
        .collect();
    args.push(closer.proof.to_string());
    args.extend(["--reason".to_owned(), reason.to_owned()]);
    args.extend(extra.iter().map(ToString::to_string));
    args
}

/// Closes `closer` and checks the code; a closing that does not succeed must leave nothing written.
pub fn close_with(
    sandbox: &Sandbox,
    code: i32,
    closer: &Closer,
    reason: &str,
    extra: &[&str],
) -> Failing<Out> {
    let args = closing(closer, reason, extra);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    if code == 0 {
        said(sandbox, "ana", 0, &refs)
    } else {
        refused(sandbox, "ana", code, &refs)
    }
}

/// Closes `closer` with the usual reason.
pub fn close(sandbox: &Sandbox, code: i32, closer: &Closer, extra: &[&str]) -> Failing<Out> {
    close_with(sandbox, code, closer, REASON, extra)
}

/// The ids of the steps that the stop asks about, in the order of the lines.
pub fn asked_in_order(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter_map(|line| line.strip_prefix("ask "))
        .filter_map(|rest| rest.split(' ').next())
        .map(str::to_owned)
        .collect()
}

/// The ids of the steps that the stop asks about, sorted.
pub fn asked(out: &Out) -> Vec<String> {
    let mut found = asked_in_order(out);
    found.sort();
    found
}

/// The first line of the output that starts with `start`.
pub fn line_with<'a>(out: &'a Out, start: &str) -> Option<&'a str> {
    out.stdout.lines().find(|line| line.starts_with(start))
}

/// How many lines of the output are an `ask` or a `see`.
pub fn shown(out: &Out) -> usize {
    out.stdout
        .lines()
        .filter(|line| line.starts_with("ask ") || line.starts_with("see "))
        .count()
}

/// The closed line of a closing that was not stopped.
pub fn closed_line(closer: &Closer) -> String {
    format!("closed {} (done)\n", closer.id)
}
