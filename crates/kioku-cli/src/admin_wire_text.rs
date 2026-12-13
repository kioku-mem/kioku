//! `kioku admin wire-text`: the owner wires the memories already saved to the things their words name, as `save` does. Without
//! `--yes` it only says what it would wire, with the count of each thing.

use crate::admin::say;
use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::session::current_dir;
use kioku_core::render::escape_line;
use kioku_core::{DrawerChoice, Store, WireTextAsk, WireTextDone, is_day};
use std::fmt::Write as _;
use std::io::Write;

const USAGE: &str = "usage: kioku admin wire-text [--drawer <id> | --all] [--since <day>] [--yes]";

/// What the owner asked for.
#[derive(Debug, Eq, PartialEq)]
pub struct WireTextOrder {
    /// The drawer asked for; with neither it nor `all`, the drawer of the folder.
    pub drawer: Option<String>,
    /// Every drawer but the personal one.
    pub all: bool,
    /// The first day of the memories that count.
    pub since: Option<String>,
    /// Whether the mentions are written.
    pub yes: bool,
}

/// Reads `kioku admin wire-text`. The line is read before the house is opened and before it is asked who calls.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "all", "since", "yes"], "admin wire-text")?;
    parsed
        .exactly(0, "admin wire-text")
        .map_err(|_| Failure::usage(USAGE))?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if drawer.is_some() && all {
        return Err(Failure::usage(format!(
            "--drawer and --all do not go together; {USAGE}"
        )));
    }
    let since = parsed.one("since")?;
    if since.as_deref().is_some_and(|day| !is_day(day)) {
        return Err(Failure::usage(format!(
            "--since takes a day as YYYY-MM-DD, like 2026-01-31; {USAGE}"
        )));
    }
    Ok(Command::WireText(WireTextOrder {
        drawer,
        all,
        since,
        yes: parsed.flag("yes"),
    }))
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// The answer: where it looked, how many memories it would wire or wired with how many mentions, and each thing.
fn report(order: &WireTextOrder, done: &WireTextDone) -> String {
    let place = done.drawer.as_ref().map_or_else(
        || "every drawer".to_owned(),
        |drawer| format!("drawer {drawer}"),
    );
    let since = order
        .since
        .as_ref()
        .map_or_else(String::new, |day| format!(" | since {day}"));
    let mut text = format!(
        "admin wire-text | {place}{since} | {} looked at\n",
        plural(done.looked, "memory", "memories")
    );
    let verb = if order.yes { "wired" } else { "would wire" };
    if done.memories == 0 {
        writeln!(text, "{verb} no memory").ok();
    } else {
        writeln!(
            text,
            "{verb} {} with {}:",
            plural(done.memories, "memory", "memories"),
            plural(done.mentions, "mention", "mentions")
        )
        .ok();
    }
    for (thing, count) in &done.things {
        let kind = thing.kind.as_deref().unwrap_or("no kind");
        writeln!(
            text,
            "  {} ({kind}, drawer {}): {count}",
            escape_line(&thing.name),
            thing.drawer
        )
        .ok();
    }
    if !order.yes {
        text.push_str("nothing is written without --yes\n");
    }
    text
}

/// Runs the wiring for the owner, who was already asked for.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(
    order: &WireTextOrder,
    caller: Option<&str>,
    store: &mut Store,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let place = if order.all || order.drawer.is_some() {
        None
    } else {
        Some(store.place(&current_dir()?)?)
    };
    let drawer = match (&order.drawer, &place) {
        (Some(named), _) => Some(DrawerChoice::Named(named)),
        (None, Some(place)) => Some(DrawerChoice::Here(place.relative.as_deref())),
        (None, None) => None,
    };
    let ask = WireTextAsk {
        drawer,
        since: order.since.as_deref(),
        write: order.yes,
    };
    let done = store.wire_text_all(caller, &ask)?;
    say(out, &report(order, &done))
}
