-- Schema version 25: an index of words for each state of a memory. The statistics that order a search come from the
-- index, so a memory that was replaced or put away weighed on the ones that count; now each state has its own index,
-- fed by a view of the memories in that state. The program gives the three of them the splitter of the house after
-- this migration. Closing a task also puts away what was of use only while the task was being done.

CREATE VIEW memory_current AS SELECT id, title, body FROM memory WHERE state = 'current';
CREATE VIEW memory_superseded AS SELECT id, title, body FROM memory WHERE state = 'superseded';
CREATE VIEW memory_archived AS SELECT id, title, body FROM memory WHERE state = 'archived';

DROP TRIGGER memory_index;
DROP TABLE memory_fts;

CREATE VIRTUAL TABLE memory_fts USING fts5(
    title,
    body,
    content = 'memory_current',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE VIRTUAL TABLE memory_superseded_fts USING fts5(
    title,
    body,
    content = 'memory_superseded',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE VIRTUAL TABLE memory_archived_fts USING fts5(
    title,
    body,
    content = 'memory_archived',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER memory_index AFTER INSERT ON memory
BEGIN
    INSERT INTO memory_fts (rowid, title, body)
    SELECT NEW.id, NEW.title, NEW.body WHERE NEW.state = 'current';
    INSERT INTO memory_superseded_fts (rowid, title, body)
    SELECT NEW.id, NEW.title, NEW.body WHERE NEW.state = 'superseded';
    INSERT INTO memory_archived_fts (rowid, title, body)
    SELECT NEW.id, NEW.title, NEW.body WHERE NEW.state = 'archived';
END;

-- The rules that run after an insert keep their order: the one that writes the event goes after the index.
DROP TRIGGER memory_saved_event;
CREATE TRIGGER memory_saved_event AFTER INSERT ON memory
BEGIN
    INSERT INTO event (agent, action, memory) VALUES (NEW.owner, 'saved', NEW.id);
END;

-- The text of a memory never changes, so what leaves an index is what went into it.
CREATE TRIGGER memory_index_state AFTER UPDATE OF state ON memory
WHEN OLD.state <> NEW.state
BEGIN
    INSERT INTO memory_fts (memory_fts, rowid, title, body)
    SELECT 'delete', OLD.id, OLD.title, OLD.body WHERE OLD.state = 'current';
    INSERT INTO memory_superseded_fts (memory_superseded_fts, rowid, title, body)
    SELECT 'delete', OLD.id, OLD.title, OLD.body WHERE OLD.state = 'superseded';
    INSERT INTO memory_archived_fts (memory_archived_fts, rowid, title, body)
    SELECT 'delete', OLD.id, OLD.title, OLD.body WHERE OLD.state = 'archived';
    INSERT INTO memory_fts (rowid, title, body)
    SELECT NEW.id, NEW.title, NEW.body WHERE NEW.state = 'current';
    INSERT INTO memory_superseded_fts (rowid, title, body)
    SELECT NEW.id, NEW.title, NEW.body WHERE NEW.state = 'superseded';
    INSERT INTO memory_archived_fts (rowid, title, body)
    SELECT NEW.id, NEW.title, NEW.body WHERE NEW.state = 'archived';
END;

-- A memory changes in three ways only: it is replaced, its task is relocated or, when it is of kind task and its task is
-- closed, it is archived.
DROP TRIGGER memory_keep;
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
    AND NOT (
        OLD.state = 'current'
        AND NEW.state = 'archived'
        AND OLD.kind = 'task'
        AND OLD.task IS NOT NULL
        AND EXISTS (SELECT 1 FROM task WHERE id = OLD.task AND state = 'closed')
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
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be changed; replace it with `kioku supersede <number> --reason <why> <title> <body>`; its drawer changes only through kioku admin relocate');
END;

-- The memories that the closed tasks leave to put away: the current ones of kind task, except the ones whose rule lives
-- in a paper and the ones that are the reason of another task that is not closed.
CREATE VIEW memory_to_archive AS
SELECT m.id, m.task, m.drawer
FROM memory AS m
JOIN task AS t ON t.id = m.task
WHERE m.kind = 'task'
    AND m.state = 'current'
    AND t.state = 'closed'
    AND NOT EXISTS (SELECT 1 FROM pin WHERE memory = m.id)
    AND NOT EXISTS (
        SELECT 1 FROM task AS other
        WHERE other.decision = m.id AND other.id <> m.task AND other.state <> 'closed'
    );

-- Closing a task archives them, with the memory that was its reason when nothing else holds it, and discards its pending
-- jots in the name of who closes. Reopening brings nothing back.
CREATE TRIGGER task_closed_archives AFTER UPDATE OF state ON task
WHEN NEW.state = 'closed' AND OLD.state <> 'closed'
BEGIN
    UPDATE memory SET state = 'archived'
    WHERE id IN (
        SELECT id FROM memory_to_archive WHERE task = NEW.id
        UNION
        SELECT id FROM memory_to_archive WHERE id = NEW.decision
    );
    UPDATE jot SET state = 'discarded', reviewed_by = (SELECT agent FROM task_step WHERE id = NEW.step)
    WHERE task = NEW.id AND state = 'unverified';
END;

INSERT INTO memory_fts (memory_fts) VALUES ('rebuild');
INSERT INTO memory_superseded_fts (memory_superseded_fts) VALUES ('rebuild');
INSERT INTO memory_archived_fts (memory_archived_fts) VALUES ('rebuild');
