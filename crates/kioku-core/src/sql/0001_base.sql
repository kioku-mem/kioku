-- Schema version 1: the base of a house. Every table is STRICT and the rules live here, so a writer that
-- skips the program is refused too.

CREATE TABLE meta (
    key TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL,
    CHECK (key <> 'house_id' OR (length(value) = 32 AND value NOT GLOB '*[^0-9a-f]*'))
) STRICT, WITHOUT ROWID;

CREATE TABLE agent (
    name TEXT NOT NULL PRIMARY KEY
        CHECK (length(name) BETWEEN 1 AND 64 AND name NOT GLOB '*[^a-z0-9_-]*' AND name NOT GLOB '-*'),
    kind TEXT NOT NULL CHECK (kind IN ('owner', 'agent', 'worker')),
    personal INTEGER NOT NULL DEFAULT 0 CHECK (personal IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE UNIQUE INDEX agent_one_owner ON agent (kind) WHERE kind = 'owner';

CREATE TRIGGER agent_keep BEFORE UPDATE ON agent
BEGIN
    SELECT RAISE(ABORT, 'an agent cannot be changed');
END;

CREATE TRIGGER agent_keep_delete BEFORE DELETE ON agent
BEGIN
    SELECT RAISE(ABORT, 'an agent cannot be deleted');
END;

CREATE TABLE drawer (
    id TEXT NOT NULL PRIMARY KEY
        CHECK (length(id) BETWEEN 1 AND 64 AND id NOT GLOB '*[^a-z0-9_-]*' AND id NOT GLOB '-*'),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    class TEXT NOT NULL CHECK (class IN ('home', 'repo', 'personal', 'system')),
    path TEXT UNIQUE CHECK (
        path = '.'
        OR (
            path <> ''
            AND path NOT GLOB '/*'
            AND path NOT GLOB '*/'
            AND path NOT GLOB '*//*'
            AND path NOT GLOB './*'
            AND path NOT GLOB '*/./*'
            AND path NOT GLOB '*/.'
            AND path <> '..'
            AND path NOT GLOB '../*'
            AND path NOT GLOB '*/../*'
            AND path NOT GLOB '*/..'
            AND path NOT GLOB '*\*'
        )
    ),
    CHECK ((class IN ('personal', 'system')) = (path IS NULL)),
    CHECK ((class = 'home') = (path = '.') OR path IS NULL)
) STRICT;

CREATE UNIQUE INDEX drawer_one_of_each ON drawer (class) WHERE class <> 'repo';

CREATE TRIGGER drawer_keep BEFORE UPDATE OF id, class, path ON drawer
BEGIN
    SELECT RAISE(ABORT, 'a drawer id, class and path cannot change');
END;

CREATE TRIGGER drawer_keep_delete BEFORE DELETE ON drawer
BEGIN
    SELECT RAISE(ABORT, 'a drawer cannot be deleted');
END;

CREATE TABLE drawer_alias (
    alias TEXT NOT NULL PRIMARY KEY
        CHECK (length(alias) BETWEEN 1 AND 64 AND alias NOT GLOB '*[^a-z0-9_-]*' AND alias NOT GLOB '-*'),
    drawer TEXT NOT NULL REFERENCES drawer (id)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER drawer_alias_not_an_id BEFORE INSERT ON drawer_alias
WHEN EXISTS (SELECT 1 FROM drawer WHERE id = NEW.alias)
BEGIN
    SELECT RAISE(ABORT, 'an alias cannot be the id of a drawer');
END;

CREATE TRIGGER drawer_alias_known_drawer BEFORE INSERT ON drawer_alias
WHEN NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer');
END;

CREATE TRIGGER drawer_id_not_an_alias BEFORE INSERT ON drawer
WHEN EXISTS (SELECT 1 FROM drawer_alias WHERE alias = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'a drawer id cannot be an existing alias');
END;

CREATE TRIGGER drawer_alias_keep BEFORE UPDATE ON drawer_alias
BEGIN
    SELECT RAISE(ABORT, 'an alias cannot be changed');
END;

CREATE TRIGGER drawer_alias_keep_delete BEFORE DELETE ON drawer_alias
BEGIN
    SELECT RAISE(ABORT, 'an alias cannot be deleted');
END;

CREATE TABLE agent_drawer (
    agent TEXT NOT NULL REFERENCES agent (name),
    drawer TEXT NOT NULL REFERENCES drawer (id),
    PRIMARY KEY (agent, drawer)
) STRICT, WITHOUT ROWID;

CREATE TABLE memory (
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
    via TEXT NOT NULL DEFAULT 'cli' CHECK (via IN ('cli', 'mcp')),
    commit_hash TEXT CHECK (
        commit_hash IS NULL
        OR (length(commit_hash) IN (40, 64) AND commit_hash NOT GLOB '*[^0-9a-f]*')
    )
) STRICT;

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

CREATE TRIGGER memory_keep BEFORE UPDATE ON memory
WHEN OLD.uid LIKE '%-%'
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be changed');
END;

CREATE TRIGGER memory_keep_delete BEFORE DELETE ON memory
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be deleted');
END;

CREATE TABLE event (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (action IN ('saved')),
    memory INTEGER REFERENCES memory (id),
    detail TEXT
) STRICT;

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
