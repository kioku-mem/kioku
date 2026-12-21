//! What a crossing of the memory with another node says of itself.

/// What an export wrote.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncPackage {
    /// The package, ready to be written or sent.
    pub text: String,
    /// How many rows it has.
    pub rows: usize,
    /// The cursor it starts after.
    pub since: String,
    /// The cursor to start after the next time.
    pub cursor: String,
    /// Whether the cursor asked for was not of this node, so that the package has everything.
    pub whole_instead: bool,
}

/// How many rows of a kind a package brought.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SyncRow {
    /// The kind: `task`, `memory`, `jot`, `step`, `note`, `link`, `replace`, `dispute`, `event`, `version` or `settle`.
    pub kind: &'static str,
    /// How many.
    pub count: usize,
}

/// What an import did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncReport {
    /// The node that made the package.
    pub node: String,
    /// The new rows by kind; empty when the house already had all of them.
    pub rows: Vec<SyncRow>,
    /// The drawers that were made.
    pub drawers: Vec<String>,
    /// The agents that were registered.
    pub agents: Vec<String>,
    /// The tasks that took another id because this house uses theirs, each with the one it had.
    pub renamed: Vec<(String, String)>,
    /// How many memories and jots took another number because this house uses theirs.
    pub renumbered: usize,
    /// The disputes that the package opened.
    pub disputes: Vec<SyncDispute>,
    /// The cursor of this node before the rows of the package.
    pub before: String,
    /// The cursor of this node after them.
    pub after: String,
    /// Up to where the other node has received from this one.
    pub seen: String,
}

/// Something that two nodes changed apart.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncDispute {
    /// Its name, for `kioku sync settle`.
    pub key: String,
    /// What was changed.
    pub about: String,
    /// The side that counts.
    pub counts: String,
    /// The other sides, which are kept.
    pub others: Vec<String>,
    /// The command that decides it, when there is one.
    pub way: String,
}

/// Another node, as this one knows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncPeer {
    /// Its id.
    pub node: String,
    /// How it was reached, when `kioku sync peer` reached it.
    pub remote: Option<String>,
    /// The cursor of that node up to which this one has received.
    pub received: String,
    /// When something was last received from it.
    pub received_at: Option<String>,
    /// The cursor of this node up to which that one has received.
    pub sent: String,
    /// When something was last sent to it.
    pub sent_at: Option<String>,
}

/// How this node stands with the others.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncStatus {
    /// The id of this node.
    pub node: String,
    /// The cursor of this node.
    pub cursor: String,
    /// The nodes it knows.
    pub peers: Vec<SyncPeer>,
    /// The open disputes.
    pub disputes: Vec<SyncDispute>,
}
