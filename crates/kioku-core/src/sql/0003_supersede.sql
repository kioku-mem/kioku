-- Schema version 3: replacing memories. A memory is never edited or deleted: a new one replaces it, and the old
-- one stays with who replaced it, when and why. Two memories can be joined with a "see also" link, and a memory
-- can say where it came from. The rules live here, so a writer that skips the program is refused too.

-- The event table is rebuilt: a CHECK cannot be widened in place, and the new actions need room.
DROP TRIGGER memory_saved_event;

CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (action IN ('saved', 'superseded', 'linked')),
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

-- A memory changes in one way only: from current to superseded, when its supersession is born.
DROP TRIGGER memory_keep;

CREATE TRIGGER memory_keep BEFORE UPDATE ON memory
WHEN OLD.uid LIKE '%-%'
    AND NOT (
        OLD.state = 'current'
        AND NEW.state = 'superseded'
        AND EXISTS (SELECT 1 FROM supersession WHERE old = OLD.id)
        AND NEW.id IS OLD.id
        AND NEW.uid IS OLD.uid
        AND NEW.drawer IS OLD.drawer
        AND NEW.task IS OLD.task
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
    SELECT RAISE(ABORT, 'a memory cannot be changed');
END;

-- The origin of a memory: a number from the old store, or a copy made by adopting another agent's memory.
CREATE TRIGGER memory_origin_is_valid BEFORE INSERT ON memory
WHEN NEW.origin IS NOT NULL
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
BEGIN
    SELECT RAISE(ABORT, 'a memory origin is engram:<number>, or a copy made with kioku adopt');
END;

CREATE UNIQUE INDEX memory_adopted_once ON memory (owner, origin) WHERE origin GLOB 'adopted:*';

CREATE UNIQUE INDEX memory_engram_once ON memory (owner, origin)
WHERE origin GLOB 'engram:*' AND state = 'current';

CREATE INDEX memory_origin ON memory (origin) WHERE origin IS NOT NULL;

-- Which memory replaced which, by whom, when and why.
CREATE TABLE supersession (
    old INTEGER NOT NULL UNIQUE REFERENCES memory (id),
    new INTEGER NOT NULL REFERENCES memory (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT supersession_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        ),
    reason TEXT NOT NULL CONSTRAINT supersession_reason_is_given CHECK (trim(reason) <> '' AND length(reason) <= 1000)
) STRICT;

CREATE INDEX supersession_new ON supersession (new);

CREATE TRIGGER supersession_known_memories BEFORE INSERT ON supersession
WHEN NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.old)
    OR NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.new)
BEGIN
    SELECT RAISE(ABORT, 'a supersession needs two memories that exist');
END;

CREATE TRIGGER supersession_known_agent BEFORE INSERT ON supersession
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER supersession_not_itself BEFORE INSERT ON supersession
WHEN NEW.old = NEW.new
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot supersede itself');
END;

CREATE TRIGGER supersession_only_current BEFORE INSERT ON supersession
WHEN (SELECT state FROM memory WHERE id = NEW.old) <> 'current'
BEGIN
    SELECT RAISE(ABORT, 'only a current memory can be superseded');
END;

CREATE TRIGGER supersession_no_cycle BEFORE INSERT ON supersession
WHEN EXISTS (
    WITH RECURSIVE ahead (id) AS (
        SELECT s.new FROM supersession AS s WHERE s.old = NEW.new
        UNION
        SELECT s.new FROM supersession AS s JOIN ahead AS a ON s.old = a.id
    )
    SELECT 1 FROM ahead WHERE id = NEW.old
)
BEGIN
    SELECT RAISE(ABORT, 'a supersession cannot make a cycle');
END;

CREATE TRIGGER supersession_dated_by_database BEFORE INSERT ON supersession
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a supersession is set by the database');
END;

CREATE TRIGGER supersession_marks_old AFTER INSERT ON supersession
BEGIN
    UPDATE memory SET state = 'superseded' WHERE id = NEW.old;
END;

CREATE TRIGGER supersession_event AFTER INSERT ON supersession
BEGIN
    INSERT INTO event (agent, action, memory, detail)
    VALUES (NEW.agent, 'superseded', NEW.old, 'by #' || NEW.new);
END;

CREATE TRIGGER supersession_keep BEFORE UPDATE ON supersession
BEGIN
    SELECT RAISE(ABORT, 'a supersession cannot be changed');
END;

CREATE TRIGGER supersession_keep_delete BEFORE DELETE ON supersession
BEGIN
    SELECT RAISE(ABORT, 'a supersession cannot be deleted');
END;

-- "See also": two current memories joined, with no direction. The smaller number goes first.
CREATE TABLE link (
    a INTEGER NOT NULL REFERENCES memory (id),
    b INTEGER NOT NULL REFERENCES memory (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT link_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        ),
    PRIMARY KEY (a, b)
) STRICT;

CREATE INDEX link_b ON link (b);

CREATE TRIGGER link_known_memories BEFORE INSERT ON link
WHEN NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.a)
    OR NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.b)
BEGIN
    SELECT RAISE(ABORT, 'a link needs two memories that exist');
END;

CREATE TRIGGER link_known_agent BEFORE INSERT ON link
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER link_not_itself BEFORE INSERT ON link
WHEN NEW.a = NEW.b
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be linked to itself');
END;

CREATE TRIGGER link_in_order BEFORE INSERT ON link
WHEN NEW.a > NEW.b
BEGIN
    SELECT RAISE(ABORT, 'a link names the smaller number first');
END;

CREATE TRIGGER link_only_current BEFORE INSERT ON link
WHEN (SELECT state FROM memory WHERE id = NEW.a) <> 'current'
    OR (SELECT state FROM memory WHERE id = NEW.b) <> 'current'
BEGIN
    SELECT RAISE(ABORT, 'only current memories can be linked');
END;

CREATE TRIGGER link_not_repeated BEFORE INSERT ON link
WHEN EXISTS (SELECT 1 FROM link WHERE a = NEW.a AND b = NEW.b)
BEGIN
    SELECT RAISE(ABORT, 'these two memories are already linked');
END;

CREATE TRIGGER link_dated_by_database BEFORE INSERT ON link
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a link is set by the database');
END;

CREATE TRIGGER link_event AFTER INSERT ON link
BEGIN
    INSERT INTO event (agent, action, memory, detail)
    VALUES (NEW.agent, 'linked', NEW.a, 'with #' || NEW.b);
END;

CREATE TRIGGER link_keep BEFORE UPDATE ON link
BEGIN
    SELECT RAISE(ABORT, 'a link cannot be changed');
END;

CREATE TRIGGER link_keep_delete BEFORE DELETE ON link
BEGIN
    SELECT RAISE(ABORT, 'a link cannot be deleted');
END;
