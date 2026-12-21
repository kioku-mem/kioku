-- Crossing the memory with other nodes. Nothing of the memory changes here: these tables hold who this node is, the
-- global key of each row that has crossed or can cross, the versions of what changes, and what each other node has.

-- The node: a name of its own, apart from the one of the house, because a house that is copied keeps its house_id.
INSERT INTO meta (key, value) VALUES ('node_id', lower(hex(randomblob(16))));

CREATE TRIGGER node_id_has_a_form_on_insert BEFORE INSERT ON meta
WHEN NEW.key = 'node_id' AND (length(NEW.value) <> 32 OR NEW.value GLOB '*[^0-9a-f]*')
BEGIN
    SELECT RAISE(ABORT, 'the id of a node is 32 hexadecimal digits');
END;

CREATE TRIGGER node_id_has_a_form_on_update BEFORE UPDATE ON meta
WHEN NEW.key = 'node_id' AND (length(NEW.value) <> 32 OR NEW.value GLOB '*[^0-9a-f]*')
BEGIN
    SELECT RAISE(ABORT, 'the id of a node is 32 hexadecimal digits');
END;

-- One row for each thing that crosses, in the order this node came to know it: seq is the cursor of the exports. gid
-- is the global key, worked out from what the row says, so it is the same in every node; local is the number or the id
-- that the row has in this house.
CREATE TABLE sync_row (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    gid TEXT NOT NULL UNIQUE CHECK (length(gid) = 32 AND gid NOT GLOB '*[^0-9a-f]*'),
    kind TEXT NOT NULL CHECK (kind IN (
        'task', 'memory', 'jot', 'step', 'note', 'link', 'replace', 'dispute', 'event', 'version', 'settle')),
    local TEXT NOT NULL
) STRICT;

CREATE INDEX sync_row_local ON sync_row (kind, local);

CREATE TRIGGER sync_row_keep BEFORE UPDATE ON sync_row
BEGIN
    SELECT RAISE(ABORT, 'the global key of a row cannot be changed');
END;

CREATE TRIGGER sync_row_keep_delete BEFORE DELETE ON sync_row
BEGIN
    SELECT RAISE(ABORT, 'the global key of a row cannot be deleted');
END;

-- One version of a part of an item that changes (the state of a task, its texts, where it hangs...). A version follows
-- its parents; two versions that nothing follows are a dispute. saw is only for a version with no parents: the events
-- of the item that the node knew, which tells an old copy of a house from a change made apart.
CREATE TABLE sync_version (
    gid TEXT NOT NULL PRIMARY KEY REFERENCES sync_row (gid),
    item TEXT NOT NULL REFERENCES sync_row (gid),
    part TEXT NOT NULL CHECK (part IN ('text', 'place', 'state', 'stuck', 'after', 'paper', 'review')),
    value TEXT NOT NULL,
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL,
    saw TEXT NOT NULL DEFAULT ''
) STRICT, WITHOUT ROWID;

CREATE INDEX sync_version_item ON sync_version (item, part);

CREATE TRIGGER sync_version_keep BEFORE UPDATE ON sync_version
BEGIN
    SELECT RAISE(ABORT, 'a version cannot be changed');
END;

CREATE TRIGGER sync_version_keep_delete BEFORE DELETE ON sync_version
BEGIN
    SELECT RAISE(ABORT, 'a version cannot be deleted');
END;

CREATE TABLE sync_parent (
    child TEXT NOT NULL REFERENCES sync_version (gid),
    parent TEXT NOT NULL REFERENCES sync_version (gid),
    PRIMARY KEY (child, parent)
) STRICT, WITHOUT ROWID;

CREATE INDEX sync_parent_parent ON sync_parent (parent);

-- What this house held of each part after the last look: when the house holds something else, somebody changed it here.
-- clash says why the version that counts could not be applied as it is.
CREATE TABLE sync_applied (
    item TEXT NOT NULL REFERENCES sync_row (gid),
    part TEXT NOT NULL,
    digest TEXT NOT NULL,
    clash TEXT,
    PRIMARY KEY (item, part)
) STRICT, WITHOUT ROWID;

-- A replacement of a memory that another node had already replaced: supersession holds one for each memory.
CREATE TABLE sync_fork (
    old INTEGER NOT NULL REFERENCES memory (id),
    new INTEGER NOT NULL REFERENCES memory (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL,
    reason TEXT NOT NULL,
    PRIMARY KEY (old, new)
) STRICT, WITHOUT ROWID;

CREATE INDEX sync_fork_new ON sync_fork (new);

-- The forks of memories that somebody looked at and left as they are.
CREATE TABLE sync_settled (
    fork TEXT NOT NULL PRIMARY KEY REFERENCES sync_row (gid),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- The names that other nodes give to a drawer of this house.
CREATE TABLE sync_drawer (
    name TEXT NOT NULL PRIMARY KEY,
    drawer TEXT NOT NULL REFERENCES drawer (id)
) STRICT, WITHOUT ROWID;

-- The other nodes: how each one is reached, up to where this node has received from it, and up to where it has received
-- from this one.
CREATE TABLE sync_peer (
    node TEXT NOT NULL PRIMARY KEY CHECK (length(node) = 32 AND node NOT GLOB '*[^0-9a-f]*'),
    remote TEXT,
    received TEXT NOT NULL DEFAULT '0',
    received_at TEXT,
    sent TEXT NOT NULL DEFAULT '0',
    sent_at TEXT
) STRICT, WITHOUT ROWID;
