//! Showing the ladder of a session. What people wrote comes out quoted: every control character is escaped, a line
//! break never starts another line and the text of the mark that says where the rung is never appears.

use crate::render::{escape_line, plural};
use crate::task_ladder::{Ladder, LadderTask};
use std::fmt::Write as _;

/// The most letters of the first line of a decision.
const QUOTE_LETTERS: usize = 160;
/// The mark at the end of the line of the rung.
const HERE: &str = " <- here";

/// What a person wrote, as one safe piece of a line. The text of the mark is escaped too, so the mark that says
/// where the rung is stays the only one in the answer.
fn quoted(text: &str) -> String {
    escape_line(text).replace(HERE.trim_start(), "<-\\u{20}here")
}

fn state_of(task: &LadderTask) -> String {
    match (task.state.as_str(), task.result.as_deref()) {
        ("closed", Some(result)) => format!("closed ({result})"),
        (state, _) => state.to_owned(),
    }
}

fn held_by(task: &LadderTask) -> String {
    match (task.state.as_str(), task.holder.as_deref()) {
        ("active" | "parked", Some(holder)) => format!(" | held by {}", escape_line(holder)),
        _ => String::new(),
    }
}

fn mark(here: bool) -> &'static str {
    if here { HERE } else { "" }
}

fn rung_line(task: &LadderTask, here: bool) -> String {
    format!(
        "  {} | {} | {}{}{}",
        task.id,
        state_of(task),
        quoted(&task.title),
        held_by(task),
        mark(here)
    )
}

/// The most letters of an agreement: all of what a session can note.
const AGREEMENT_LETTERS: usize = 200;

/// The first line of a body that is not blank, cut to `letters` letters.
fn first_line(body: &str, letters: usize) -> String {
    let line = body
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if line.chars().nth(letters).is_none() {
        return quoted(line);
    }
    let kept: String = line.chars().take(letters.saturating_sub(3)).collect();
    format!("{}...", quoted(&kept))
}

/// The agreements go before the steps and the decisions, so an answer that is cut at its end keeps them.
fn agreements_part(out: &mut String, ladder: &Ladder) {
    if ladder.agreements.is_empty() {
        return;
    }
    out.push_str("agreements:\n");
    for agreement in &ladder.agreements {
        writeln!(
            out,
            "  #{} | {} | {}: {}",
            agreement.number,
            agreement.task,
            quoted(&agreement.key),
            first_line(&agreement.text, AGREEMENT_LETTERS)
        )
        .ok();
    }
    if ladder.more_agreements > 0 {
        writeln!(
            out,
            "  {}: kioku show {}",
            plural(ladder.more_agreements, "more agreement", "more agreements"),
            ladder.rung
        )
        .ok();
    }
}

fn decisions_part(out: &mut String, ladder: &Ladder) {
    if ladder.decisions.is_empty() {
        out.push_str("decisions: none\n");
        return;
    }
    out.push_str("decisions of this line, the newest first:\n");
    for decision in &ladder.decisions {
        writeln!(
            out,
            "  #{} | {} | {}\n    > {}",
            decision.number,
            decision.task,
            quoted(&decision.title),
            first_line(&decision.body, QUOTE_LETTERS)
        )
        .ok();
    }
    if ladder.more_decisions > 0 {
        writeln!(
            out,
            "  {}: kioku search --task {} <words>",
            plural(ladder.more_decisions, "more decision", "more decisions"),
            ladder.rung
        )
        .ok();
    }
}

fn rungs_part(out: &mut String, ladder: &Ladder) {
    let Some((mother, title)) = &ladder.mother else {
        return;
    };
    writeln!(out, "rungs of {mother} | {}:", quoted(title)).ok();
    for task in &ladder.rungs {
        out.push_str(&rung_line(task, task.id == ladder.rung));
        out.push('\n');
    }
    if ladder.more_rungs > 0 {
        writeln!(
            out,
            "  {}: kioku show {mother}",
            plural(ladder.more_rungs, "more rung", "more rungs")
        )
        .ok();
    }
    if let Some(task) = &ladder.apart {
        out.push_str(&rung_line(task, true));
        out.push('\n');
    }
}

/// The ladder of a task. `given` says that the caller named the task, and not the session.
#[must_use]
pub fn ladder_report(ladder: &Ladder, given: bool) -> String {
    let work = &ladder.work;
    let source = if given { "given" } else { "session" };
    let mut out = format!("ladder {} | work {} | {source}\n", ladder.rung, work.id);
    writeln!(
        out,
        "work {} | {} | {}{}{}",
        work.id,
        quoted(&work.title),
        state_of(work),
        held_by(work),
        mark(work.id == ladder.rung)
    )
    .ok();
    writeln!(out, "  why: {}", quoted(&ladder.why)).ok();
    if let Some(description) = &ladder.description {
        writeln!(out, "  description: {}", quoted(description)).ok();
    }
    if let Some((name, id)) = &ladder.area {
        writeln!(out, "area: {} ({id}) | kioku show {id}", quoted(name)).ok();
    }
    agreements_part(&mut out, ladder);
    rungs_part(&mut out, ladder);
    decisions_part(&mut out, ladder);
    if ladder.others > 0 {
        writeln!(
            out,
            "other memories in this line: {} | kioku show {}",
            ladder.others, ladder.rung
        )
        .ok();
    }
    writeln!(
        out,
        "to change the ladder when the plan changes: `kioku edit {r} --reason <why>`, `kioku move {r} --to <parent> --reason <why>`, or `kioku close {r} --abandoned --reason <why>` and open a new step with `kioku open --parent <task> --why <why> <title>`",
        r = ladder.rung
    )
    .ok();
    out
}

/// What a session that has no rung is told.
#[must_use]
pub fn no_rung_report() -> String {
    "ladder | no rung\n\
     this session has no rung yet; what is in progress may belong to another session or to another day\n\
     name the task with `kioku ladder <task>`, or take one with `kioku take <task>`\n"
        .to_owned()
}
