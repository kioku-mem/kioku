//! Reading `kioku save` into a command.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;

pub(crate) fn save_command(parsed: &Parsed) -> Result<Command, Failure> {
    let allowed: &[&str] = if parsed.flag("new") && parsed.one("task")?.is_some() {
        &["drawer", "kind", "origin", "task", "thing", "new"]
    } else {
        &["drawer", "kind", "origin", "task", "thing"]
    };
    parsed.allow(allowed, "save")?;
    let [title, body] = parsed.exactly(2, "save <title> <body>")? else {
        return Err(Failure::usage(
            "usage: kioku save [--drawer <id>] [--task <task>] --kind <kind> [--thing <name>[:<kind>]]... <title> <body>",
        ));
    };
    let things = crate::wire::things(parsed)?;
    Ok(Command::Save {
        drawer: parsed.one("drawer")?,
        kind: parsed.one("kind")?,
        origin: parsed.one("origin")?,
        task: parsed.one("task")?,
        allow_alike: parsed.flag("new"),
        things,
        title: title.clone(),
        body: body.clone(),
    })
}
