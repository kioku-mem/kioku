-- Schema version 21: importing memories from other stores.
--
-- Rebuilds the memory table so that `via` admits 'import' alongside 'cli' and 'mcp', following the SQLite table
-- rebuild procedure (see 0018_relocation.sql and migrate.rs: foreign_keys off, legacy_alter_table on, foreign-key
-- check before commit).
--
-- Every index and trigger of memory from schema 20 is created again in the same order so trigger firing order does
-- not change. Existing rows (via = 'cli' or 'mcp') keep their exact rules and memory_engram_once stays untouched,
-- so existing houses with historical duplicate engram origins (one superseded, one current) upgrade cleanly.
-- Imported rows (via = 'import') get their own unique index (memory_imported_once), generalized <source>:<id>
-- origins, and original creation dates up to the database clock.

CREATE TEMP TABLE IF NOT EXISTS _memory_seq_keep (seq INTEGER NOT NULL);
DELETE FROM _memory_seq_keep;
INSERT INTO _memory_seq_keep (seq)
SELECT seq FROM sqlite_sequence WHERE name = 'memory';

CREATE TABLE memory_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    uid TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    drawer TEXT NOT NULL REFERENCES drawer (id),
    task TEXT,
    kind TEXT NOT NULL CHECK (kind IN ('task', 'lesson', 'knowledge', 'decision')),
    title TEXT NOT NULL CHECK (trim(title) <> ''),
    body TEXT NOT NULL CHECK (trim(body) <> ''),
    state TEXT NOT NULL DEFAULT 'current' CHECK (state IN ('current', 'superseded', 'archived')),
    owner TEXT NOT NULL REFERENCES agent (name),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CHECK (created_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    origin TEXT,
    via TEXT NOT NULL DEFAULT 'cli' CHECK (via IN ('cli', 'mcp', 'import')),
    commit_hash TEXT CHECK (
        commit_hash IS NULL
        OR (length(commit_hash) IN (40, 64) AND commit_hash NOT GLOB '*[^0-9a-f]*')
    )
) STRICT;

INSERT INTO memory_next (
    id, uid, drawer, task, kind, title, body, state, owner, created_at, origin, via, commit_hash
)
SELECT
    id, uid, drawer, task, kind, title, body, state, owner, created_at, origin, via, commit_hash
FROM memory;

DROP TABLE memory;
ALTER TABLE memory_next RENAME TO memory;

DELETE FROM sqlite_sequence WHERE name = 'memory';
INSERT INTO sqlite_sequence (name, seq)
SELECT 'memory', max(
    coalesce((SELECT max(seq) FROM _memory_seq_keep), 0),
    coalesce((SELECT max(id) FROM memory), 0)
)
WHERE EXISTS (SELECT 1 FROM _memory_seq_keep)
   OR EXISTS (SELECT 1 FROM memory);
DROP TABLE _memory_seq_keep;

CREATE INDEX memory_drawer ON memory (drawer);

CREATE TRIGGER memory_known_drawer BEFORE INSERT ON memory
WHEN NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer');
END;

CREATE TRIGGER memory_known_owner BEFORE INSERT ON memory
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.owner)
BEGIN
    SELECT RAISE(ABORT, 'unknown owner');
END;

CREATE TRIGGER memory_born_current BEFORE INSERT ON memory
WHEN NEW.state <> 'current'
BEGIN
    SELECT RAISE(ABORT, 'a memory is born current');
END;

CREATE TRIGGER memory_uid_is_assigned BEFORE INSERT ON memory
WHEN NEW.uid LIKE '%-%'
BEGIN
    SELECT RAISE(ABORT, 'the global id is assigned by the database');
END;

CREATE TRIGGER memory_assign_uid AFTER INSERT ON memory
BEGIN
    UPDATE memory
    SET uid = (SELECT value FROM meta WHERE key = 'house_id') || '-' || NEW.id
    WHERE id = NEW.id;
END;

CREATE TRIGGER memory_index AFTER INSERT ON memory
BEGIN
    INSERT INTO memory_fts (rowid, title, body) VALUES (NEW.id, NEW.title, NEW.body);
END;

CREATE TRIGGER memory_origin_is_valid BEFORE INSERT ON memory
WHEN (
    NEW.via = 'import'
    AND (
        NEW.origin IS NULL
        OR instr(NEW.origin, ':') <= 1
        OR length(substr(NEW.origin, 1, instr(NEW.origin, ':') - 1)) > 32
        OR substr(NEW.origin, 1, instr(NEW.origin, ':') - 1) NOT GLOB '[a-z0-9]*'
        OR substr(NEW.origin, 1, instr(NEW.origin, ':') - 1) GLOB '*[^a-z0-9-]*'
        OR substr(NEW.origin, 1, instr(NEW.origin, ':') - 1) = 'adopted'
        OR length(substr(NEW.origin, instr(NEW.origin, ':') + 1)) < 1
        OR length(substr(NEW.origin, instr(NEW.origin, ':') + 1)) > 128
        OR substr(NEW.origin, instr(NEW.origin, ':') + 1) GLOB '*[^A-Za-z0-9._:/#-]*'
    )
) OR (
    NEW.via <> 'import'
    AND NEW.origin IS NOT NULL
    AND NOT (
        (
            NEW.origin GLOB 'engram:[0-9]*'
            AND NEW.origin NOT GLOB 'engram:*[^0-9]*'
            AND length(NEW.origin) <= 25
        )
        OR (
            NEW.origin GLOB 'adopted:*#[0-9]*'
            AND NEW.origin NOT GLOB 'adopted:*#*[^0-9]*'
            AND EXISTS (
                SELECT 1 FROM memory AS source
                WHERE source.id = CAST(substr(NEW.origin, instr(NEW.origin, '#') + 1) AS INTEGER)
                    AND NEW.origin = 'adopted:' || source.owner || '#' || source.id
                    AND source.owner <> NEW.owner
                    AND source.state = 'current'
                    AND source.drawer = NEW.drawer
                    AND source.kind = NEW.kind
                    AND source.title = NEW.title
                    AND source.body = NEW.body
            )
        )
    )
)
BEGIN
    SELECT RAISE(ABORT, 'a memory origin is engram:<number>, a copy made with kioku adopt, or <source>:<id> on import');
END;

CREATE UNIQUE INDEX memory_adopted_once ON memory (owner, origin) WHERE origin GLOB 'adopted:*';

CREATE UNIQUE INDEX memory_engram_once ON memory (owner, origin)
WHERE origin GLOB 'engram:*' AND state = 'current';

CREATE INDEX memory_origin ON memory (origin) WHERE origin IS NOT NULL;

CREATE UNIQUE INDEX memory_imported_once ON memory (owner, origin)
WHERE via = 'import' AND origin IS NOT NULL;

CREATE TRIGGER memory_not_by_a_worker BEFORE INSERT ON memory
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.owner AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot own a memory; it leaves a jot instead');
END;

CREATE TRIGGER memory_known_task BEFORE INSERT ON memory
WHEN NEW.task IS NOT NULL AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER memory_task_drawer BEFORE INSERT ON memory
WHEN NEW.task IS NOT NULL AND (SELECT drawer FROM task WHERE id = NEW.task) <> NEW.drawer
BEGIN
    SELECT RAISE(ABORT, 'a memory lives in the drawer of its task');
END;

CREATE TRIGGER memory_task_keep BEFORE UPDATE ON memory
WHEN OLD.uid LIKE '%-%' AND NEW.task IS NOT OLD.task
BEGIN
    SELECT RAISE(ABORT, 'the task of a memory cannot change');
END;

CREATE INDEX memory_task ON memory (task, state) WHERE task IS NOT NULL;

CREATE TRIGGER memory_saved_event AFTER INSERT ON memory
BEGIN
    INSERT INTO event (agent, action, memory) VALUES (NEW.owner, 'saved', NEW.id);
END;

CREATE TRIGGER memory_keep_delete BEFORE DELETE ON memory
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be deleted; replace it with `kioku supersede <number> --reason <why> <title> <body>`');
END;

CREATE TRIGGER memory_dated_by_database BEFORE INSERT ON memory
WHEN (
    NEW.via <> 'import'
    AND NEW.created_at IS NOT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
) OR (
    NEW.via = 'import'
    AND (
        NEW.origin IS NULL
        OR NEW.created_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    )
)
BEGIN
    SELECT RAISE(ABORT, 'the date of a memory is set by the database; leave created_at out and the database writes it');
END;

CREATE TRIGGER memory_keep BEFORE UPDATE ON memory
WHEN OLD.uid LIKE '%-%'
    AND NEW.task IS OLD.task
    AND NOT (
        OLD.state = 'current'
        AND NEW.state = 'superseded'
        AND EXISTS (SELECT 1 FROM supersession WHERE old = OLD.id)
        AND NEW.id IS OLD.id
        AND NEW.uid IS OLD.uid
        AND NEW.drawer IS OLD.drawer
        AND NEW.kind IS OLD.kind
        AND NEW.title IS OLD.title
        AND NEW.body IS OLD.body
        AND NEW.owner IS OLD.owner
        AND NEW.created_at IS OLD.created_at
        AND NEW.origin IS OLD.origin
        AND NEW.via IS OLD.via
        AND NEW.commit_hash IS OLD.commit_hash
    )
    AND NOT (
        NEW.drawer IS NOT OLD.drawer
        AND EXISTS (
            SELECT 1 FROM relocation_row AS r
            WHERE r.id = (SELECT max(id) FROM relocation_row)
                AND r.kind = 'memory' AND r.item = CAST(OLD.id AS TEXT)
                AND r.from_drawer = OLD.drawer AND r.to_drawer = NEW.drawer
        )
        AND NEW.id IS OLD.id
        AND NEW.uid IS OLD.uid
        AND NEW.kind IS OLD.kind
        AND NEW.title IS OLD.title
        AND NEW.body IS OLD.body
        AND NEW.state IS OLD.state
        AND NEW.owner IS OLD.owner
        AND NEW.created_at IS OLD.created_at
        AND NEW.origin IS OLD.origin
        AND NEW.via IS OLD.via
        AND NEW.commit_hash IS OLD.commit_hash
    )
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be changed; replace it with `kioku supersede <number> --reason <why> <title> <body>`; its drawer changes only through kioku admin relocate');
END;
