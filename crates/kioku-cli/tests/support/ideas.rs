//! Helpers for the tests of ideas that run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::tasks::{opened_id, said};
use std::error::Error;

/// Writes an idea down as `agent` in the folder of the house, checks that it was written, and returns its id.
pub fn idea(sandbox: &Sandbox, agent: &str, text: &str) -> Result<String, Box<dyn Error>> {
    let out = said(sandbox, agent, 0, &["open", "--idea", text])?;
    Ok(opened_id(&out))
}

/// The ids of the lines of a list, in the order they come: the lines whose second field is a state.
pub fn listed(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| {
            line.split(" | ")
                .nth(1)
                .is_some_and(|state| ["open", "active", "parked", "closed"].contains(&state))
        })
        .filter_map(|line| line.split(' ').next().map(str::to_owned))
        .collect()
}

/// The ids of a list, sorted, so that two lists compare whatever their order.
pub fn sorted(out: &Out) -> Vec<String> {
    let mut ids = listed(out);
    ids.sort();
    ids
}

/// The first line of what a run printed.
pub fn first_line(out: &Out) -> &str {
    out.stdout.lines().next().unwrap_or_default()
}
