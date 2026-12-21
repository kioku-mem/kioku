//! What `kioku sync` prints. Titles and texts of the memory are on one line, with their control characters escaped.

use crate::render::escape_line;
use crate::sync::{SyncDispute, SyncPeer, SyncReport, SyncStatus};
use std::fmt::Write as _;

/// What is said when nobody has anything to decide.
const NO_DISPUTES: &str = "disputes: none\n";

/// How the line with the two cursors of an import begins.
const CURSOR_LINE: &str = "cursor ";

fn dispute_text(dispute: &SyncDispute) -> String {
    let mut text = format!(
        "dispute {} | {}\n",
        dispute.key,
        escape_line(&dispute.about)
    );
    writeln!(text, "  counts: {}", escape_line(&dispute.counts)).ok();
    for other in &dispute.others {
        writeln!(text, "  kept: {}", escape_line(other)).ok();
    }
    if !dispute.way.is_empty() {
        writeln!(text, "  decide it: {}", dispute.way).ok();
    }
    writeln!(
        text,
        "  leave it as it is: kioku sync settle {}",
        dispute.key
    )
    .ok();
    text
}

fn when(at: Option<&str>) -> String {
    at.map_or_else(|| "never".to_owned(), |at| format!("at {at}"))
}

fn peer_line(peer: &SyncPeer) -> String {
    let mut line = format!("peer {}", peer.node);
    if let Some(remote) = &peer.remote {
        write!(line, " | {}", escape_line(remote)).ok();
    }
    write!(
        line,
        " | received up to {} {}",
        peer.received,
        when(peer.received_at.as_deref())
    )
    .ok();
    write!(
        line,
        " | sent up to {} {}",
        peer.sent,
        when(peer.sent_at.as_deref())
    )
    .ok();
    line.push('\n');
    line
}

/// What `kioku sync status` prints: the node, the others and what is open between them.
#[must_use]
pub fn sync_status_report(status: &SyncStatus) -> String {
    let mut text = format!("node {} | cursor {}\n", status.node, status.cursor);
    if status.peers.is_empty() {
        text.push_str("peers: none; cross with one with `kioku sync peer <remote>`\n");
    }
    for peer in &status.peers {
        text.push_str(&peer_line(peer));
    }
    if status.disputes.is_empty() {
        text.push_str(NO_DISPUTES);
    } else {
        writeln!(text, "disputes: {}", status.disputes.len()).ok();
    }
    for dispute in &status.disputes {
        text.push_str(&dispute_text(dispute));
    }
    text
}

/// What an import brought.
#[must_use]
pub fn sync_brought_report(report: &SyncReport) -> String {
    let mut text = format!("imported from node {} | ", report.node);
    if report.rows.is_empty() {
        text.push_str("nothing new");
    } else {
        let rows: Vec<String> = report
            .rows
            .iter()
            .map(|row| format!("{} {}", row.kind, row.count))
            .collect();
        text.push_str(&rows.join(", "));
    }
    text.push('\n');
    if !report.drawers.is_empty() {
        writeln!(text, "new drawers: {}", report.drawers.join(", ")).ok();
    }
    if !report.agents.is_empty() {
        writeln!(
            text,
            "new agents: {} | none may use the personal drawer until the owner allows it here",
            report.agents.join(", ")
        )
        .ok();
    }
    for (was, id) in &report.renamed {
        writeln!(
            text,
            "task {was} of the other node is {id} here: this house has another {was}"
        )
        .ok();
    }
    if report.renumbered > 0 {
        writeln!(
            text,
            "{} memories and jots have another number here: this house uses theirs",
            report.renumbered
        )
        .ok();
    }
    for dispute in &report.disputes {
        text.push_str(&dispute_text(dispute));
    }
    text
}

/// What `kioku sync import` prints. Its last line is the one that `kioku sync peer` reads from the other node.
#[must_use]
pub fn sync_import_report(report: &SyncReport) -> String {
    format!(
        "{}{CURSOR_LINE}{} -> {}\n",
        sync_brought_report(report),
        report.before,
        report.after
    )
}

/// The two cursors of the last line of what an import printed, or `None` when it has no such line.
#[must_use]
pub fn read_import_cursors(printed: &str) -> Option<(String, String)> {
    printed
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(CURSOR_LINE))
        .and_then(|rest| rest.split_once(" -> "))
        .map(|(before, after)| (before.to_owned(), after.to_owned()))
}

/// What `kioku sync settle` prints.
#[must_use]
pub fn sync_settled_line(dispute: &SyncDispute) -> String {
    format!(
        "settled {} | {} | it stays as it is here, and the other nodes learn it in the next crossing\n",
        dispute.key,
        escape_line(&dispute.about)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> SyncReport {
        SyncReport {
            node: "0f".repeat(16),
            rows: Vec::new(),
            drawers: Vec::new(),
            agents: Vec::new(),
            renamed: Vec::new(),
            renumbered: 0,
            disputes: vec![SyncDispute {
                key: "0123456789".to_owned(),
                about: "memory #1 was replaced in two nodes".to_owned(),
                counts: "cursor 1 -> 2\ncursor 3 -> 4".to_owned(),
                others: Vec::new(),
                way: String::new(),
            }],
            before: "7-0a1b2c3d".to_owned(),
            after: "9-0a1b2c3e".to_owned(),
            seen: "0".to_owned(),
        }
    }

    // a text of the memory cannot pass for the line that the other node reads.
    #[test]
    fn the_cursors_are_read_from_the_last_line() {
        let printed = sync_import_report(&report());
        assert!(printed.contains("nothing new"), "{printed}");
        assert_eq!(
            read_import_cursors(&printed),
            Some(("7-0a1b2c3d".to_owned(), "9-0a1b2c3e".to_owned()))
        );
        assert_eq!(read_import_cursors("nothing"), None);
    }
}
