-- Schema version 4: jots, the rules for workers, and the personal drawer. A jot is a note that any agent may
-- leave; it stays unverified until the owner or an agent reviews it, and a worker may leave nothing else. The
-- rules live here, so a writer that skips the program is refused too.

-- The event table is rebuilt again: the new actions need room. The triggers that write to it go first and come
-- back after the rebuild.
DROP TRIGGER memory_saved_event;
DROP TRIGGER supersession_event;
DROP TRIGGER link_event;

CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (action IN ('saved', 'superseded', 'linked', 'jotted', 'reviewed')),
    memory INTEGER REFERENCES memory (id),
    detail TEXT
) STRICT;

INSERT INTO event_next (id, at, agent, action, memory, detail)
SELECT id, at, agent, action, memory, detail FROM event;

DROP TABLE event;
ALTER TABLE event_next RENAME TO event;

CREATE INDEX event_memory ON event (memory);

CREATE TRIGGER event_keep BEFORE UPDATE ON event
BEGIN
    SELECT RAISE(ABORT, 'an event cannot be changed');
END;

CREATE TRIGGER event_keep_delete BEFORE DELETE ON event
BEGIN
    SELECT RAISE(ABORT, 'an event cannot be deleted');
END;

CREATE TRIGGER memory_saved_event AFTER INSERT ON memory
BEGIN
    INSERT INTO event (agent, action, memory) VALUES (NEW.owner, 'saved', NEW.id);
END;

CREATE TRIGGER supersession_event AFTER INSERT ON supersession
BEGIN
    INSERT INTO event (agent, action, memory, detail)
    VALUES (NEW.agent, 'superseded', NEW.old, 'by #' || NEW.new);
END;

CREATE TRIGGER link_event AFTER INSERT ON link
BEGIN
    INSERT INTO event (agent, action, memory, detail)
    VALUES (NEW.agent, 'linked', NEW.a, 'with #' || NEW.b);
END;

-- A worker reads and leaves jots, nothing else: it owns no memory, makes no replacement and no link, and it is
-- never allowed in the personal drawer.
CREATE TRIGGER memory_not_by_a_worker BEFORE INSERT ON memory
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.owner AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot own a memory; it leaves a jot instead');
END;

CREATE TRIGGER supersession_not_by_a_worker BEFORE INSERT ON supersession
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot replace a memory; it leaves a jot instead');
END;

CREATE TRIGGER link_not_by_a_worker BEFORE INSERT ON link
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot link memories; it leaves a jot instead');
END;

CREATE TRIGGER agent_worker_not_personal BEFORE INSERT ON agent
WHEN NEW.kind = 'worker' AND NEW.personal = 1
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot be allowed in the personal drawer');
END;

-- The jots, numbered apart from the memories.
CREATE TABLE jot (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    drawer TEXT NOT NULL REFERENCES drawer (id),
    author TEXT NOT NULL REFERENCES agent (name),
    text TEXT NOT NULL
        CONSTRAINT jot_text_is_not_empty CHECK (trim(text, ' ' || char(9, 10, 11, 12, 13)) <> ''),
    state TEXT NOT NULL DEFAULT 'unverified' CHECK (state IN ('unverified', 'accepted', 'discarded')),
    job TEXT
        CONSTRAINT jot_job_has_a_form CHECK (
            job IS NULL OR (length(job) BETWEEN 1 AND 64 AND job NOT GLOB '*[^a-z0-9_-]*')
        ),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT jot_date_has_a_form CHECK (
            created_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        ),
    reviewed_by TEXT REFERENCES agent (name)
) STRICT;

CREATE INDEX jot_drawer ON jot (drawer);

CREATE TRIGGER jot_known_drawer BEFORE INSERT ON jot
WHEN NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer');
END;

CREATE TRIGGER jot_known_author BEFORE INSERT ON jot
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.author)
BEGIN
    SELECT RAISE(ABORT, 'unknown author');
END;

CREATE TRIGGER jot_born_unverified BEFORE INSERT ON jot
WHEN NEW.state <> 'unverified' OR NEW.reviewed_by IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a jot is born unverified');
END;

CREATE TRIGGER jot_personal_needs_permission BEFORE INSERT ON jot
WHEN (SELECT class FROM drawer WHERE id = NEW.drawer) = 'personal'
    AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.author AND personal = 1)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

CREATE TRIGGER jot_event AFTER INSERT ON jot
BEGIN
    INSERT INTO event (agent, action, detail) VALUES (NEW.author, 'jotted', 'jot #' || NEW.id);
END;

-- A jot never changes, except that it is reviewed once.
CREATE TRIGGER jot_keep BEFORE UPDATE ON jot
WHEN NEW.id IS NOT OLD.id
    OR NEW.drawer IS NOT OLD.drawer
    OR NEW.author IS NOT OLD.author
    OR NEW.text IS NOT OLD.text
    OR NEW.job IS NOT OLD.job
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'a jot cannot be changed, only reviewed');
END;

CREATE TRIGGER jot_keep_delete BEFORE DELETE ON jot
BEGIN
    SELECT RAISE(ABORT, 'a jot cannot be deleted');
END;

CREATE TRIGGER jot_review_once BEFORE UPDATE ON jot
WHEN OLD.state <> 'unverified'
    AND (NEW.state IS NOT OLD.state OR NEW.reviewed_by IS NOT OLD.reviewed_by)
BEGIN
    SELECT RAISE(ABORT, 'a reviewed jot cannot change again');
END;

CREATE TRIGGER jot_review_to BEFORE UPDATE ON jot
WHEN OLD.state = 'unverified'
    AND NEW.state NOT IN ('accepted', 'discarded')
    AND (NEW.state IS NOT OLD.state OR NEW.reviewed_by IS NOT OLD.reviewed_by)
BEGIN
    SELECT RAISE(ABORT, 'a jot is reviewed from unverified to accepted or discarded, and no other way');
END;

CREATE TRIGGER jot_review_by BEFORE UPDATE ON jot
WHEN OLD.state = 'unverified'
    AND NEW.state IN ('accepted', 'discarded')
    AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.reviewed_by AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a jot is reviewed by an agent that exists and is not a worker');
END;

CREATE TRIGGER jot_review_event AFTER UPDATE ON jot
WHEN OLD.state = 'unverified' AND NEW.state <> OLD.state
BEGIN
    INSERT INTO event (agent, action, detail)
    VALUES (NEW.reviewed_by, 'reviewed', 'jot #' || NEW.id || ' ' || NEW.state);
END;

-- The words of the jots. The splitter is the one of the memories; the program aligns it after this migration.
CREATE VIRTUAL TABLE jot_fts USING fts5(
    text,
    content = 'jot',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER jot_index AFTER INSERT ON jot
BEGIN
    INSERT INTO jot_fts (rowid, text) VALUES (NEW.id, NEW.text);
END;
