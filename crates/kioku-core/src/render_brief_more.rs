//! Showing the sections of the second delivery of the brief: where the caller wrote last, what waits for the owner,
//! the owner's oks, the areas, the tasks with every part closed, the tasks that come from a memory that no longer
//! counts and the quiet tasks.

use crate::brief_extra::{Areas, Last, Pick, Picks, Quiet, Tail};
use crate::idle::DEFAULT_DAYS;
use crate::render::escape_line;
use crate::render_brief::place_options;
use crate::render_fit::{NOTE_UNITS, Piece, fit};
use crate::search::Scope;

/// The head of a line: two spaces, the drawer in brackets when the whole house is shown, and the id.
fn head(pick: &Pick, every: bool) -> String {
    if every {
        format!("  [{}] {} | ", pick.drawer, pick.id)
    } else {
        format!("  {} | ", pick.id)
    }
}

fn rest(out: &mut Vec<String>, more: usize, order: &str, scope: Scope<'_>) {
    if more > 0 {
        out.push(format!(
            "  and {more} more | {order}{}",
            place_options(scope)
        ));
    }
}

/// What the owner is called for the one who reads: `you` for the owner.
fn called(owner: &str, caller: &str) -> String {
    if owner == caller {
        "you".to_owned()
    } else {
        escape_line(owner)
    }
}

/// Where the one who comes in wrote last: the state and the holder of each task, the day and the note it has.
pub(crate) fn last(out: &mut Vec<String>, rows: &[Last], caller: &str) {
    if rows.is_empty() {
        return;
    }
    out.push("where you wrote last, in any drawer:".to_owned());
    for row in rows {
        let holder = match row.holder.as_deref() {
            Some(holder) if holder == caller => "you".to_owned(),
            Some(holder) => escape_line(holder),
            None => "nobody".to_owned(),
        };
        let head = format!(
            "  {} | {}, held by {holder} | {} | ",
            row.id, row.state, row.day
        );
        out.push(match &row.note {
            Some(note) => fit(&[
                Piece::fixed(head),
                Piece::free(&row.title, 2),
                Piece::fixed(" | note: "),
                Piece::free(note, 1).keeping(NOTE_UNITS),
            ]),
            None => fit(&[Piece::fixed(head), Piece::free(&row.title, 1)]),
        });
    }
}

/// What waits for the owner.
pub(crate) fn waiting(
    out: &mut Vec<String>,
    picks: &Picks,
    (owner, caller): (&str, &str),
    (scope, every): (Scope<'_>, bool),
) {
    if picks.rows.is_empty() {
        return;
    }
    let name = called(owner, caller);
    out.push(fit(&[Piece::fixed(format!("waiting for {name}:"))]));
    for pick in &picks.rows {
        out.push(fit(&[
            Piece::fixed(head(pick, every)),
            Piece::free(&pick.title, 1),
            Piece::fixed(format!(" | for {name}")),
        ]));
    }
    rest(out, picks.more, "kioku list --for-owner", scope);
}

/// The oks of the owner of the last day.
pub(crate) fn oks(
    out: &mut Vec<String>,
    picks: &Picks,
    caller: &str,
    (scope, every): (Scope<'_>, bool),
) {
    if picks.rows.is_empty() {
        return;
    }
    out.push("ok from the owner, last 24 hours:".to_owned());
    for pick in &picks.rows {
        let closer = pick.who.as_deref().unwrap_or_default();
        let who = if closer == caller {
            "you".to_owned()
        } else {
            escape_line(closer)
        };
        out.push(fit(&[
            Piece::fixed(head(pick, every)),
            Piece::free(&pick.title, 2),
            Piece::fixed(format!(" | closed by {who} | ok: ")),
            Piece::free(&pick.text, 1).keeping(NOTE_UNITS),
        ]));
    }
    rest(out, picks.more, "kioku list --closed", scope);
}

/// The tasks with every part closed.
pub(crate) fn mothers(out: &mut Vec<String>, picks: &Picks, (scope, every): (Scope<'_>, bool)) {
    if picks.rows.is_empty() {
        return;
    }
    out.push("decide, all their parts are closed:".to_owned());
    for pick in &picks.rows {
        out.push(fit(&[
            Piece::fixed(head(pick, every)),
            Piece::free(&pick.title, 1),
        ]));
    }
    rest(out, picks.more, "kioku list --no-live-children", scope);
}

/// The tasks that come from a memory that no longer counts.
pub(crate) fn stale(out: &mut Vec<String>, picks: &Picks, (scope, every): (Scope<'_>, bool)) {
    if picks.rows.is_empty() {
        return;
    }
    out.push("decisions that changed:".to_owned());
    for pick in &picks.rows {
        out.push(fit(&[
            Piece::fixed(head(pick, every)),
            Piece::free(&pick.title, 1),
            Piece::fixed(format!(" | {}", pick.text)),
        ]));
    }
    rest(out, picks.more, "kioku list --stale-decision", scope);
}

fn tasks(count: usize) -> String {
    if count == 1 {
        "1 task".to_owned()
    } else {
        format!("{count} tasks")
    }
}

fn quiet_tail(quiet: &Quiet, owner: &str) -> String {
    let others = "already asked by another session";
    match quiet.tail {
        Tail::CountOnly => "count only".to_owned(),
        Tail::NotWritten => "not written down".to_owned(),
        Tail::Ask if quiet.rows.is_empty() => others.to_owned(),
        Tail::Ask => {
            let still = if quiet.total == 1 {
                "it still stands"
            } else {
                "they still stand"
            };
            let ask = format!("ask {} if {still}", escape_line(owner));
            if quiet.by_another {
                format!("{ask} | {others}")
            } else {
                ask
            }
        }
    }
}

/// The quiet tasks.
pub(crate) fn quiet(
    out: &mut Vec<String>,
    quiet: &Quiet,
    owner: &str,
    (scope, every): (Scope<'_>, bool),
) {
    if quiet.total == 0 && !quiet.by_another {
        return;
    }
    out.push(fit(&[Piece::fixed(format!(
        "quiet: {}, more than {DEFAULT_DAYS} days without moving | {}",
        tasks(quiet.total),
        quiet_tail(quiet, owner)
    ))]));
    for pick in &quiet.rows {
        out.push(fit(&[
            Piece::fixed(head(pick, every)),
            Piece::free(&pick.title, 1),
            Piece::fixed(format!(" | quiet {} days", pick.text)),
        ]));
    }
    let more = quiet.total.saturating_sub(quiet.rows.len());
    if !quiet.rows.is_empty() {
        rest(out, more, "kioku idle --no-mark", scope);
    }
}

/// The areas of the drawer.
pub(crate) fn areas(out: &mut Vec<String>, areas: &Areas, scope: Scope<'_>) {
    if areas.is_blank() {
        return;
    }
    out.push("areas:".to_owned());
    for line in &areas.lines {
        out.push(fit(&[
            Piece::fixed("  "),
            Piece::free(&line.name, 1),
            Piece::fixed(format!(
                " | {} | {} active | {} ready | {} waiting",
                line.id, line.active, line.ready, line.waiting
            )),
        ]));
    }
    crate::render_brief_common::common(out, &areas.common, &areas.drawer);
    rest(out, areas.more, "kioku list --areas", scope);
    if !areas.lines.is_empty() && areas.loose > 0 {
        let names: Vec<&str> = areas.lines.iter().map(|line| line.name.as_str()).collect();
        out.push(fit(&[
            Piece::fixed(format!(
                "  without an area: {} alive | areas: ",
                areas.loose
            )),
            Piece::free(&names.join(", "), 1),
        ]));
    }
    if areas.crossing > 0 {
        out.push(fit(&[
            Piece::fixed(format!(
                "  of another drawer's area: {} alive | ",
                areas.crossing
            )),
            Piece::free(&areas.crossing_names.join(", "), 1),
        ]));
    }
}
