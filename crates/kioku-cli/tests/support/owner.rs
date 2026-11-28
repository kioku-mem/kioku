//! Helpers for the tests of the tasks that wait for the owner of the house, which run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::tasks::{opened_id, run, text};
use std::error::Error;

/// Opens a task of the owner as `agent`, checks the answer and the state it is born in, and returns its id.
pub fn owner_open(sandbox: &Sandbox, agent: &str, title: &str) -> Result<String, Box<dyn Error>> {
    let out = run(
        sandbox,
        agent,
        &[
            "open",
            "--for",
            "owner",
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    let id = opened_id(&out);
    assert_eq!(
        out.stdout,
        format!("opened {id} | drawer home | parked | for owner\n")
    );
    Ok(id)
}

/// What a refusal must not change: every row that counts, the text of each task, who holds it and its mark, and the
/// state of each memory and each dispute.
pub fn frozen(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    text(
        sandbox,
        "SELECT (SELECT count(*) FROM memory) || ' ' || (SELECT count(*) FROM event) || ' ' || \
         (SELECT count(*) FROM task_edit) || ' ' || (SELECT count(*) FROM task_handoff) || ' ' || \
         (SELECT count(*) FROM task_note) || ' ' || (SELECT count(*) FROM task_step) || ' ' || \
         (SELECT count(*) FROM dispute) || ' ' || (SELECT count(*) FROM owner_phrase) || ' ' || \
         coalesce((SELECT group_concat(id || ':' || title || ':' || why || ':' || coalesce(name, '-') || ':' || \
         coalesce(description, '-') || ':' || state || ':' || coalesce(holder, '-') || ':' || for_owner || ':' || \
         coalesce(parent, '-') || ':' || coalesce(stuck, '-') || ':' || coalesce(decision, '-') || ':' || \
         coalesce(proof, '-'), ';') FROM (SELECT * FROM task ORDER BY id)), '') || ' ' || \
         coalesce((SELECT group_concat(id || state, ',') FROM (SELECT id, state FROM memory ORDER BY id)), '')",
    )
}

/// Runs the program as `agent`, checks that it was refused with `code`, that every needle is in what it said and
/// that it left nothing written, not even the decision that was going to keep the phrase.
pub fn refuse(
    sandbox: &Sandbox,
    agent: &str,
    code: i32,
    args: &[&str],
    needles: &[&str],
) -> Result<Out, Box<dyn Error>> {
    let before = frozen(sandbox)?;
    let out = run(sandbox, agent, args)?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    for needle in needles {
        assert!(
            out.all().contains(needle),
            "{args:?} does not say {needle}: {out:?}"
        );
    }
    assert_eq!(frozen(sandbox)?, before, "{args:?} left something written");
    Ok(out)
}

/// The number of the decision that the answer names with its `proof: memory #<n>` line.
pub fn proof_of(out: &Out) -> String {
    out.stdout
        .lines()
        .find_map(|line| line.strip_prefix("proof: memory #"))
        .unwrap_or_default()
        .to_owned()
}

/// What a decision of a task says, as `kind|owner|task|title|body`.
pub fn decision(sandbox: &Sandbox, number: &str) -> Result<String, Box<dyn Error>> {
    text(
        sandbox,
        &format!(
            "SELECT kind || '|' || owner || '|' || coalesce(task, '-') || '|' || title || '|' || body FROM memory WHERE id = {number}"
        ),
    )
}

/// Saves a memory in a task as `agent` and returns its number.
pub fn save_in(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    kind: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    // the body is made of the title, so two memories with different titles are not alike for the door of saving
    let body = format!("{title} {title}");
    let out = run(
        sandbox,
        agent,
        &["save", "--task", task, "--kind", kind, title, &body],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(out
        .stdout
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned())
}

/// The arguments of `kioku edit <id> --for <to> --reason Because [--ok <phrase>]`.
pub fn give<'a>(id: &'a str, to: &'a str, ok: Option<&'a str>) -> Vec<&'a str> {
    let mut args = vec!["edit", id, "--for", to, "--reason", "Because"];
    if let Some(phrase) = ok {
        args.extend(["--ok", phrase]);
    }
    args
}
