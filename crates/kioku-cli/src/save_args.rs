//! Reading `kioku save` into a command.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use kioku_core::ticket_shaped;

const USAGE: &str = "usage: kioku save [--drawer <id>] [--task <task>] [--new <ticket>] --kind <kind> [--thing <name>[:<kind>]]... <title> <body>";

/// The failure of a `--new` with no value or with a value that is not a ticket: the ticket comes from the stop.
pub(crate) fn no_ticket() -> Failure {
    Failure::usage(
        "--new takes the ticket of a stop, as in `--new <ticket>`: the ticket comes from the stop; run the command without --new and, if it stops, its last line gives the ticket",
    )
}

pub(crate) fn save_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &["drawer", "kind", "origin", "task", "thing", "new"],
        "save",
    )?;
    let ticket = parsed.one("new")?;
    if ticket.as_deref().is_some_and(|given| !ticket_shaped(given)) {
        return Err(no_ticket());
    }
    let [title, body] = parsed
        .exactly(2, "save <title> <body>")
        .map_err(|_| Failure::usage(USAGE))?
    else {
        return Err(Failure::usage(USAGE));
    };
    let things = crate::wire::things(parsed)?;
    Ok(Command::Save {
        drawer: parsed.one("drawer")?,
        kind: parsed.one("kind")?,
        origin: parsed.one("origin")?,
        task: parsed.one("task")?,
        ticket,
        things,
        title: title.clone(),
        body: body.clone(),
    })
}
