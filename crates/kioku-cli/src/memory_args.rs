//! Reading the commands that replace and adopt memories.

use crate::args::Command;
use crate::failure::Failure;
use crate::hash_hint::exactly_numbered;
use crate::parsed::Parsed;
use kioku_core::render::escape_line;

/// A memory number as typed: digits, with an optional `#` in front.
pub(crate) fn number(text: &str) -> Result<i64, Failure> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    digits
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| Failure::usage(format!("'{}' is not a memory number", escape_line(text))))
}

pub(crate) fn supersede(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["merge", "kind", "reason"], "supersede")?;
    let usage = "usage: kioku supersede <number> [--merge <number>]... [--kind <kind>] --reason <why> [--] <title> <body>";
    let [first, title, body] = exactly_numbered(
        parsed,
        3,
        "supersede <number> <title> <body>",
        (1, "kioku supersede 5 --reason <why> <title> <body>"),
    )?
    else {
        return Err(Failure::usage(usage));
    };
    let mut numbers = vec![number(first)?];
    for text in parsed.values("merge") {
        let merged = number(&text)?;
        if numbers.contains(&merged) {
            return Err(Failure::usage(format!(
                "memory #{merged} is listed twice; list each memory once"
            )));
        }
        numbers.push(merged);
    }
    let reason = parsed
        .one("reason")?
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| Failure::usage("--reason is required: say why the memory is replaced"))?;
    Ok(Command::Supersede {
        numbers,
        kind: parsed.one("kind")?,
        reason,
        title: title.clone(),
        body: body.clone(),
    })
}

pub(crate) fn adopt(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "adopt")?;
    let [text] = exactly_numbered(parsed, 1, "adopt <number>", (1, "kioku adopt 5"))? else {
        return Err(Failure::usage("usage: kioku adopt <number>"));
    };
    Ok(Command::Adopt {
        number: number(text)?,
    })
}

pub(crate) fn link(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "link")?;
    let [first, second] =
        exactly_numbered(parsed, 2, "link <number> <number>", (2, "kioku link 5 6"))?
    else {
        return Err(Failure::usage("usage: kioku link <number> <number>"));
    };
    Ok(Command::Link {
        first: number(first)?,
        second: number(second)?,
    })
}

pub(crate) fn pin(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "pin")?;
    let [text, paper] = exactly_numbered(
        parsed,
        2,
        "pin <number> <paper>",
        (1, "kioku pin 5 <paper>"),
    )?
    else {
        return Err(Failure::usage("usage: kioku pin <number> <paper>"));
    };
    let number = number(text)?;
    kioku_core::pin::check_paper(paper)?;
    Ok(Command::Pin {
        number,
        paper: paper.clone(),
    })
}

pub(crate) fn health(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "health")?;
    parsed.exactly(0, "health")?;
    Ok(Command::Health)
}

pub(crate) fn jot(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "task"], "jot")?;
    let [text] = parsed.exactly(1, "jot <text>")? else {
        return Err(Failure::usage(
            "usage: kioku jot [--drawer <id>] [--task <task>] [--] <text>",
        ));
    };
    Ok(Command::Jot {
        drawer: parsed.one("drawer")?,
        task: parsed.one("task")?,
        text: text.clone(),
    })
}

pub(crate) fn history(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "history")?;
    let [text] = exactly_numbered(parsed, 1, "history <number>", (1, "kioku history 5"))? else {
        return Err(Failure::usage("usage: kioku history <number>"));
    };
    if crate::task_args::is_task_id(text) {
        return Ok(crate::task_args::history(text));
    }
    Ok(Command::History {
        number: number(text)?,
    })
}
