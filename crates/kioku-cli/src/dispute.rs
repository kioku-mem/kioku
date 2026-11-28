//! The `kioku dispute` command: two memories that clash become one question for the owner.

use crate::args::Command;
use crate::failure::Failure;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{locate_home, required_agent};
use kioku_core::Store;
use kioku_core::render::escape_line;
use kioku_core::render_dispute::disputed_report;
use std::io::Write;

const USAGE: &str = "usage: kioku dispute <number> --against <number> [--why <text>]";

fn number(text: &str) -> Result<i64, Failure> {
    crate::memory_args::number(text).map_err(|_| {
        Failure::usage(format!(
            "'{}' is not a memory number; {USAGE}",
            escape_line(text)
        ))
    })
}

pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["against", "why"], "dispute")?;
    let [first] = parsed.exactly(1, "dispute <number>")? else {
        return Err(Failure::usage(USAGE));
    };
    let Some(second) = parsed.one("against")? else {
        return Err(Failure::usage(format!(
            "--against is required: say which memory this one clashes with; {USAGE}"
        )));
    };
    let (first, second) = (number(first)?, number(&second)?);
    if first == second {
        return Err(Failure::usage(format!(
            "a memory is not disputed against itself; {USAGE}"
        )));
    }
    let why = parsed.one("why")?;
    if why.as_deref().is_some_and(|text| text.trim().is_empty()) {
        return Err(Failure::usage(format!(
            "--why cannot be blank: leave it out, or say what clashes; {USAGE}"
        )));
    }
    Ok(Command::Dispute { first, second, why })
}

pub(crate) fn run(
    first: i64,
    second: i64,
    why: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let mut store = Store::open(&home)?;
    let disputed = store.dispute(&caller, (first, second), why)?;
    say(out, &disputed_report(&disputed))
}
