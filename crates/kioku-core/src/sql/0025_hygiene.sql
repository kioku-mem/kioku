-- Schema version 25: an index of words for each state of a memory. The statistics that order a search come from the
-- index, so a memory that was replaced or put away weighed on the ones that count; now each state has its own index,
-- fed by a view of the memories in that state. The program gives the three of them the splitter of the house after
-- this migration.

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

INSERT INTO memory_fts (memory_fts) VALUES ('rebuild');
INSERT INTO memory_superseded_fts (memory_superseded_fts) VALUES ('rebuild');
INSERT INTO memory_archived_fts (memory_archived_fts) VALUES ('rebuild');
