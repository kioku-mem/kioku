//! `kioku sync peer`: crossing both ways with another node in one command. It brings what the other one learned, and then
//! sends what the other one lacks. Each half is whole on its own: when the second one fails, the first one stays, and the
//! same command again goes on from there.

use crate::failure::Failure;
use crate::nodes_transport::Way;
use crate::notes::say;
use kioku_core::Store;
use kioku_core::render::escape_line;
use kioku_core::render_sync::sync_brought_report;
use std::io::Write;

/// The package with what the other node learned after what this one has received from it.
fn pull(store: &Store, caller: &str, way: &Way<'_>) -> Result<String, Failure> {
    let since = store.sync_received(caller, way.remote)?;
    if since != "0" {
        let text = way.run(&format!("sync export --since {since}"), None)?;
        if !store.sync_leaves_gap(caller, &text)? {
            return Ok(text);
        }
        // Another node answers now where that one did, so all of it is asked for.
    }
    way.run("sync export", None)
}

/// Crosses both ways with the node of `way`.
pub(crate) fn run(
    store: &mut Store,
    caller: &str,
    way: &Way<'_>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let remote = escape_line(way.remote);
    let text = pull(store, caller, way)?;
    let report = store.sync_import(caller, &text)?;
    store.sync_reached(caller, &report.node, way.remote, (None, None))?;
    say(out, &sync_brought_report(&report))?;
    let package = store.sync_export_but(
        caller,
        Some(&report.seen),
        Some((&report.before, &report.after)),
    )?;
    if package.since == package.cursor {
        return say(out, &format!("nothing to send to {remote}\n"));
    }
    let printed = way
        .run("sync import", Some(&package.text))
        .map_err(|failure| Failure {
            message: format!(
                "what {remote} had is here, but what this node has did not go there; run the same command again when it is mended: {}",
                failure.message
            ),
            ..failure
        })?;
    // What the other node says that it has now is not taken as received: only a package says it, with the rows in it. The next
    // crossing brings back what went now, and it is known by its keys.
    store.sync_reached(
        caller,
        &report.node,
        way.remote,
        (None, Some(&package.cursor)),
    )?;
    let rows = package.rows;
    say(out, &format!("sent {rows} rows to {remote}, which said:\n"))?;
    let lines: Vec<&str> = printed.lines().collect();
    for line in lines.split_last().map_or(&[][..], |(_, before)| before) {
        say(out, &format!("  {}\n", escape_line(line)))?;
    }
    Ok(())
}
