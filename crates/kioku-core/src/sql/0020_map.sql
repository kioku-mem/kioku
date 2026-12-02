-- Schema version 20: the map. Things (the names a house talks about), their aliases, the cables that join two things with a
-- phrase copied from a memory or a paper, the mentions (which memory names which thing) and the moves of a thing between
-- drawers. Every table is STRICT and the rules live here, so a writer that skips the program is refused too, and every
-- refusal says what to do instead. Nothing is deleted. A merge of two things is one update of the thing that goes away
-- (it names who and when); the rows that point to it then move to the other one, and only that move is let through.
-- No rule that exists is changed: the new rules sit on the new tables and only look at the memories, the drawers and the
-- agents.

CREATE TABLE thing (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    drawer TEXT NOT NULL REFERENCES drawer (id),
    name TEXT NOT NULL CONSTRAINT thing_name_has_a_form CHECK (
        length(name) BETWEEN 1 AND 200
        AND trim(name, ' ' || char(9, 10, 11, 12, 13)) = name
        AND name NOT GLOB ('*[' || char(1) || '-' || char(31) || char(127) || ']*')
    ),
    -- The plain form of the name is worked out by the program. The database only checks its shape: no capitals, no
    -- accents, no quotes, no control characters, one space between words. It cannot check that it comes from the name.
    -- The quotes and the letters with an accent that are refused are written as code points, so that the file stays
    -- in ASCII: the quotes are 171, 187, 34, 8220 and 8221, and the letters are the ones of Spanish, French,
    -- Portuguese, Italian and German with a mark, in capitals and in lower case. A function of the database takes at
    -- most eight arguments, so they come in groups of eight.
    plain TEXT NOT NULL CONSTRAINT thing_plain_has_a_form CHECK (
        length(plain) BETWEEN 1 AND 200
        AND trim(plain, ' ' || char(9, 10, 11, 12, 13)) = plain
        AND plain NOT GLOB '*  *'
        AND plain NOT GLOB '*[A-Z]*'
        AND plain NOT GLOB ('*[' || char(1) || '-' || char(31) || char(127)
            || char(171, 187, 34, 8220, 8221)
            || char(193, 192, 194, 196, 195, 201, 200, 202)
            || char(203, 205, 204, 206, 207, 211, 210, 212)
            || char(214, 213, 218, 217, 219, 220, 209, 199)
            || char(225, 224, 226, 228, 227, 233, 232, 234)
            || char(235, 237, 236, 238, 239, 243, 242, 244)
            || char(246, 245, 250, 249, 251, 252, 241, 231)
            || ']*')
    ),
    kind TEXT CONSTRAINT thing_kind_is_listed CHECK (kind IS NULL OR kind IN (
        'person', 'agent', 'company', 'machine', 'program', 'data', 'paper', 'flow',
        'channel', 'site', 'rule', 'campaign', 'publication')),
    fixed INTEGER NOT NULL DEFAULT 0 CHECK (fixed IN (0, 1)),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) CONSTRAINT thing_date_has_a_form CHECK (
        at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    merged_at TEXT CONSTRAINT thing_merge_date_has_a_form CHECK (
        merged_at IS NULL
        OR merged_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    merged_by TEXT REFERENCES agent (name),
    merged_into INTEGER REFERENCES thing (id),
    CONSTRAINT thing_merge_is_whole CHECK (
        (merged_at IS NULL) = (merged_into IS NULL) AND (merged_at IS NULL) = (merged_by IS NULL)),
    CONSTRAINT thing_not_merged_into_itself CHECK (merged_into IS NULL OR merged_into <> id)
) STRICT;

CREATE UNIQUE INDEX thing_one ON thing (drawer, plain, ifnull(kind, ''));
CREATE INDEX thing_plain ON thing (plain);

CREATE TABLE thing_alias (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thing INTEGER NOT NULL REFERENCES thing (id),
    alias TEXT NOT NULL CONSTRAINT thing_alias_has_a_form CHECK (
        length(alias) BETWEEN 1 AND 200
        AND trim(alias, ' ' || char(9, 10, 11, 12, 13)) = alias
        AND alias NOT GLOB ('*[' || char(1) || '-' || char(31) || char(127) || ']*')
    ),
    plain TEXT NOT NULL CONSTRAINT thing_alias_plain_has_a_form CHECK (
        length(plain) BETWEEN 1 AND 200
        AND trim(plain, ' ' || char(9, 10, 11, 12, 13)) = plain
        AND plain NOT GLOB '*  *'
        AND plain NOT GLOB '*[A-Z]*'
        AND plain NOT GLOB ('*[' || char(1) || '-' || char(31) || char(127)
            || char(171, 187, 34, 8220, 8221)
            || char(193, 192, 194, 196, 195, 201, 200, 202)
            || char(203, 205, 204, 206, 207, 211, 210, 212)
            || char(214, 213, 218, 217, 219, 220, 209, 199)
            || char(225, 224, 226, 228, 227, 233, 232, 234)
            || char(235, 237, 236, 238, 239, 243, 242, 244)
            || char(246, 245, 250, 249, 251, 252, 241, 231)
            || ']*')
    ),
    memory INTEGER REFERENCES memory (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) CONSTRAINT thing_alias_date_has_a_form CHECK (
        at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z')
) STRICT;

CREATE UNIQUE INDEX thing_alias_one ON thing_alias (thing, plain);
CREATE INDEX thing_alias_plain ON thing_alias (plain);

CREATE TABLE cable (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    from_thing INTEGER NOT NULL REFERENCES thing (id),
    kind TEXT NOT NULL CONSTRAINT cable_kind_is_listed CHECK (kind IN (
        'part_of', 'lives_in', 'runs_on', 'uses', 'produces', 'leads_to', 'marks', 'done_by', 'belongs_to',
        'replaces', 'depends_on', 'notifies_via', 'answers_via', 'notifies', 'links_to', 'located_in',
        'comes_from', 'works_with')),
    to_thing INTEGER NOT NULL REFERENCES thing (id),
    state TEXT NOT NULL CONSTRAINT cable_state_is_listed CHECK (state IN ('done', 'decided', 'trial')),
    memory INTEGER REFERENCES memory (id),
    paper TEXT CONSTRAINT cable_paper_has_a_form CHECK (
        paper IS NULL
        OR (length(paper) BETWEEN 1 AND 200
            AND trim(paper, ' ' || char(9, 10, 11, 12, 13)) = paper
            AND paper NOT GLOB ('*[' || char(1) || '-' || char(31) || char(127) || ']*'))
    ),
    phrase TEXT NOT NULL CONSTRAINT cable_phrase_has_a_form CHECK (
        trim(phrase, ' ' || char(9, 10, 11, 12, 13)) <> '' AND length(phrase) <= 2000),
    phrase2 TEXT CONSTRAINT cable_phrase2_has_a_form CHECK (
        phrase2 IS NULL OR (trim(phrase2, ' ' || char(9, 10, 11, 12, 13)) <> '' AND length(phrase2) <= 2000)),
    said_on TEXT NOT NULL CONSTRAINT cable_said_on_has_a_form CHECK (
        said_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    agent TEXT NOT NULL REFERENCES agent (name),
    confirmed INTEGER NOT NULL DEFAULT 0 CHECK (confirmed IN (0, 1)),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) CONSTRAINT cable_date_has_a_form CHECK (
        at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    retired_at TEXT CONSTRAINT cable_retired_date_has_a_form CHECK (
        retired_at IS NULL
        OR retired_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    retired_by TEXT REFERENCES agent (name),
    retired_from INTEGER REFERENCES memory (id),
    retired_phrase TEXT CONSTRAINT cable_retired_phrase_has_a_form CHECK (
        retired_phrase IS NULL
        OR (trim(retired_phrase, ' ' || char(9, 10, 11, 12, 13)) <> '' AND length(retired_phrase) <= 2000)),
    retired_phrase2 TEXT CONSTRAINT cable_retired_phrase2_has_a_form CHECK (
        retired_phrase2 IS NULL
        OR (trim(retired_phrase2, ' ' || char(9, 10, 11, 12, 13)) <> '' AND length(retired_phrase2) <= 2000)),
    CONSTRAINT cable_has_one_origin CHECK ((memory IS NULL) <> (paper IS NULL)),
    CONSTRAINT cable_not_itself CHECK (from_thing <> to_thing),
    CONSTRAINT cable_retired_has_who CHECK ((retired_at IS NULL) = (retired_by IS NULL)),
    CONSTRAINT cable_retired_from_has_a_phrase CHECK ((retired_from IS NULL) = (retired_phrase IS NULL)),
    CONSTRAINT cable_retired_from_is_retired CHECK (retired_from IS NULL OR retired_at IS NOT NULL),
    CONSTRAINT cable_retired_phrase2_has_a_phrase CHECK (retired_phrase2 IS NULL OR retired_phrase IS NOT NULL)
) STRICT;

CREATE UNIQUE INDEX cable_live_once ON cable
    (from_thing, kind, to_thing, state, ifnull(memory, 0), ifnull(paper, ''), agent) WHERE retired_at IS NULL;
CREATE INDEX cable_to ON cable (to_thing);
CREATE INDEX cable_memory ON cable (memory) WHERE memory IS NOT NULL;

CREATE TABLE mention (
    memory INTEGER NOT NULL REFERENCES memory (id),
    thing INTEGER NOT NULL REFERENCES thing (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) CONSTRAINT mention_date_has_a_form CHECK (
        at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    by_cable INTEGER NOT NULL DEFAULT 0 CHECK (by_cable IN (0, 1)),
    retired_at TEXT CONSTRAINT mention_retired_date_has_a_form CHECK (
        retired_at IS NULL
        OR retired_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    retired_by TEXT REFERENCES agent (name),
    CONSTRAINT mention_retired_has_who CHECK ((retired_at IS NULL) = (retired_by IS NULL)),
    CONSTRAINT mention_only_by_cable_retires CHECK (retired_at IS NULL OR by_cable = 1),
    PRIMARY KEY (memory, thing)
) STRICT, WITHOUT ROWID;

CREATE INDEX mention_thing ON mention (thing);

CREATE TABLE thing_move (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thing INTEGER NOT NULL REFERENCES thing (id),
    from_drawer TEXT NOT NULL REFERENCES drawer (id),
    to_drawer TEXT NOT NULL REFERENCES drawer (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) CONSTRAINT thing_move_date_has_a_form CHECK (
        at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'),
    CONSTRAINT thing_move_changes_drawer CHECK (from_drawer <> to_drawer)
) STRICT;

CREATE INDEX thing_move_thing ON thing_move (thing);

-- The version of the rule that works out the plain form of a name. If the rule changes, the number changes and every
-- plain form is worked out again.
INSERT INTO meta (key, value) VALUES ('plain_version', '1');

-- ---------------------------------------------------------------------------------------------------------------------
-- thing
-- ---------------------------------------------------------------------------------------------------------------------

CREATE TRIGGER thing_known_drawer BEFORE INSERT ON thing
WHEN NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer AND class <> 'system')
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer ''' || NEW.drawer || ''': a thing lives in a drawer that exists; `kioku admin drawer list` lists them');
END;

CREATE TRIGGER thing_known_agent BEFORE INSERT ON thing
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a thing is declared by an agent that is not a worker: a worker that finds something keeps it with `kioku jot`');
END;

CREATE TRIGGER thing_personal_needs_permission BEFORE INSERT ON thing
WHEN EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer AND class = 'personal')
    AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND personal = 1)
BEGIN
    SELECT RAISE(ABORT, 'the personal drawer is for who may write in it: ask the owner to allow it, or declare the thing in a drawer of work');
END;

CREATE TRIGGER thing_tied_agent BEFORE INSERT ON thing
WHEN EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.agent)
    AND NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.agent AND drawer = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer ''' || NEW.drawer || ''': an agent tied to some drawers writes only in them; declare the thing in one of yours');
END;

CREATE TRIGGER thing_fixed_by_the_owner BEFORE INSERT ON thing
WHEN NEW.fixed = 1 AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'owner')
BEGIN
    SELECT RAISE(ABORT, 'only the owner fixes a thing: ask the owner, who loads it with `kioku admin thing load <file>`');
END;

CREATE TRIGGER thing_born_unmerged BEFORE INSERT ON thing
WHEN NEW.merged_at IS NOT NULL OR NEW.merged_by IS NOT NULL OR NEW.merged_into IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a thing is born whole: it is merged later, with `kioku admin thing merge <a> <b>`');
END;

CREATE TRIGGER thing_dated_by_database BEFORE INSERT ON thing
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a thing is put by the database: leave `at` out');
END;

CREATE TRIGGER thing_keep BEFORE UPDATE OF id, name, plain, fixed, agent, at ON thing
BEGIN
    SELECT RAISE(ABORT, 'a thing keeps its name, who declared it and when: say the new name as an alias with `kioku wire <number> --alias <alias> --thing <name>`');
END;

CREATE TRIGGER thing_kind_once BEFORE UPDATE OF kind ON thing
WHEN OLD.kind IS NOT NULL AND NEW.kind IS NOT OLD.kind
BEGIN
    SELECT RAISE(ABORT, 'a thing has one kind and it does not change: if it is another thing, declare it with its kind and merge the two');
END;

-- A thing changes drawer by a row of thing_move that says from which drawer to which, and by no other way.
CREATE TRIGGER thing_drawer_moves_with_a_row BEFORE UPDATE OF drawer ON thing
WHEN NEW.drawer IS NOT OLD.drawer
    AND NOT EXISTS (
        SELECT 1 FROM thing_move AS m
        WHERE m.id = (SELECT max(id) FROM thing_move WHERE thing = OLD.id)
            AND m.thing = OLD.id AND m.from_drawer = OLD.drawer AND m.to_drawer = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'a thing changes drawer with a move: ask the owner, who uses `kioku admin thing move <name> --to <drawer>`');
END;

-- Merging marks the thing that goes away: who merges (only the owner), when (the database says it) and into which one.
CREATE TRIGGER thing_merge_marks BEFORE UPDATE OF merged_at, merged_by, merged_into ON thing
WHEN OLD.merged_into IS NULL AND NEW.merged_into IS NOT NULL
    AND (
        NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.merged_by AND kind = 'owner')
        OR NEW.merged_at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        OR NOT EXISTS (SELECT 1 FROM thing WHERE id = NEW.merged_into AND merged_into IS NULL)
        OR EXISTS (
            SELECT 1 FROM thing AS t
            JOIN drawer AS a ON a.id = OLD.drawer JOIN drawer AS b ON b.id = t.drawer
            WHERE t.id = NEW.merged_into
                AND (a.class = 'system' OR b.class = 'system'
                     OR ((a.class = 'personal' OR b.class = 'personal') AND a.id <> b.id)))
    )
BEGIN
    SELECT RAISE(ABORT, 'a merge is made by the owner, with the date of the database, into a thing that is not merged, and what is personal does not cross drawers: `kioku admin thing merge <a> <b>`');
END;

-- The things that were merged into the one that now goes away follow it, so there are no chains.
CREATE TRIGGER thing_merge_follows BEFORE UPDATE OF merged_at, merged_by, merged_into ON thing
WHEN OLD.merged_into IS NOT NULL
    AND (NEW.merged_at IS NOT OLD.merged_at
         OR NEW.merged_by IS NOT OLD.merged_by
         OR (NEW.merged_into IS NOT OLD.merged_into
             AND NOT EXISTS (SELECT 1 FROM thing WHERE id = OLD.merged_into AND merged_into IS NEW.merged_into)))
BEGIN
    SELECT RAISE(ABORT, 'a merge is not undone or changed: a thing already merged only follows the one it was merged into when that one is merged in turn');
END;

CREATE TRIGGER thing_keep_delete BEFORE DELETE ON thing
BEGIN
    SELECT RAISE(ABORT, 'a thing is not deleted: merge it into the right one with `kioku admin thing merge <a> <b>`');
END;

-- ---------------------------------------------------------------------------------------------------------------------
-- thing_alias
-- ---------------------------------------------------------------------------------------------------------------------

CREATE TRIGGER thing_alias_known BEFORE INSERT ON thing_alias
WHEN NOT EXISTS (SELECT 1 FROM thing WHERE id = NEW.thing AND merged_into IS NULL)
BEGIN
    SELECT RAISE(ABORT, 'the thing ' || NEW.thing || ' does not exist or is merged'
        || ifnull((SELECT ': it is now thing ' || merged_into FROM thing WHERE id = NEW.thing AND merged_into IS NOT NULL), '')
        || ': give the alias to the one that stays');
END;

CREATE TRIGGER thing_alias_from_a_memory BEFORE INSERT ON thing_alias
WHEN NEW.memory IS NULL AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'owner')
BEGIN
    SELECT RAISE(ABORT, 'an alias without a memory is put only by the owner (a merge or a load): say it from a memory with `kioku wire <number> --alias <alias> --thing <name>`');
END;

CREATE TRIGGER thing_alias_known_memory BEFORE INSERT ON thing_alias
WHEN NEW.memory IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer
    WHERE m.id = NEW.memory AND m.state = 'current' AND d.class <> 'system')
BEGIN
    SELECT RAISE(ABORT, 'the memory ' || NEW.memory || ' does not exist, is not current or is internal: say the alias from a memory that is current');
END;

CREATE TRIGGER thing_alias_known_agent BEFORE INSERT ON thing_alias
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'an alias is given by an agent that is not a worker: a worker that finds something keeps it with `kioku jot`');
END;

-- What is personal does not cross: a personal memory is said only by who may write in the personal drawer, and a
-- personal thing takes aliases only from its own drawer (or from the owner, with no memory, when two are merged).
CREATE TRIGGER thing_alias_personal BEFORE INSERT ON thing_alias
WHEN (NEW.memory IS NOT NULL
        AND EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = NEW.memory AND d.class = 'personal')
        AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND personal = 1))
    OR (EXISTS (SELECT 1 FROM thing AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.thing AND d.class = 'personal')
        AND NEW.memory IS NOT NULL
        AND NOT EXISTS (SELECT 1 FROM memory AS m JOIN thing AS t ON t.drawer = m.drawer WHERE m.id = NEW.memory AND t.id = NEW.thing))
BEGIN
    SELECT RAISE(ABORT, 'what is personal does not cross: a personal memory is said by who may write in the personal drawer, and a personal thing takes aliases only from a personal memory');
END;

CREATE TRIGGER thing_alias_personal_for_personal BEFORE INSERT ON thing_alias
WHEN NEW.memory IS NOT NULL
    AND EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = NEW.memory AND d.class = 'personal')
    AND NOT EXISTS (SELECT 1 FROM thing AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.thing AND d.class = 'personal')
BEGIN
    SELECT RAISE(ABORT, 'an alias that a personal memory gives is for a personal thing: a personal name does not name what is common');
END;

CREATE TRIGGER thing_alias_tied_agent BEFORE INSERT ON thing_alias
WHEN NEW.memory IS NOT NULL
    AND EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.agent)
    AND (NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN memory AS m ON m.drawer = a.drawer WHERE a.agent = NEW.agent AND m.id = NEW.memory)
         OR NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN thing AS t ON t.drawer = a.drawer WHERE a.agent = NEW.agent AND t.id = NEW.thing))
BEGIN
    SELECT RAISE(ABORT, 'an agent tied to some drawers writes only in them: the memory and the thing have to be in a drawer of yours');
END;

-- An alias said from a memory is not the name or the alias of another live thing of the drawer of the thing, of the drawer
-- of the memory or of home. An alias that a personal memory gave does not count for a memory that is not personal, so it
-- is not named. The owner's alias with no memory (a merge, a load) is let through.
CREATE TRIGGER thing_alias_not_taken BEFORE INSERT ON thing_alias
WHEN NEW.memory IS NOT NULL AND (
    EXISTS (
        SELECT 1 FROM thing AS t
        WHERE t.id <> NEW.thing AND t.merged_into IS NULL AND t.plain = NEW.plain
            AND (t.drawer = (SELECT drawer FROM thing WHERE id = NEW.thing)
                 OR t.drawer = (SELECT drawer FROM memory WHERE id = NEW.memory)
                 OR (t.drawer = (SELECT id FROM drawer WHERE class = 'home')
                     AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.agent)
                          OR EXISTS (SELECT 1 FROM agent_drawer AS ad WHERE ad.agent = NEW.agent AND ad.drawer = t.drawer)))))
    OR EXISTS (
        SELECT 1 FROM thing_alias AS x
        JOIN thing AS t ON t.id = x.thing AND t.merged_into IS NULL
        WHERE x.plain = NEW.plain AND x.thing <> NEW.thing
            AND (t.drawer = (SELECT drawer FROM thing WHERE id = NEW.thing)
                 OR t.drawer = (SELECT drawer FROM memory WHERE id = NEW.memory)
                 OR (t.drawer = (SELECT id FROM drawer WHERE class = 'home')
                     AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.agent)
                          OR EXISTS (SELECT 1 FROM agent_drawer AS ad WHERE ad.agent = NEW.agent AND ad.drawer = t.drawer))))
            AND (x.memory IS NULL
                 OR NOT EXISTS (SELECT 1 FROM memory AS xm JOIN drawer AS xd ON xd.id = xm.drawer WHERE xm.id = x.memory AND xd.class = 'personal')
                 OR EXISTS (SELECT 1 FROM memory AS nm JOIN drawer AS nd ON nd.id = nm.drawer WHERE nm.id = NEW.memory AND nd.class = 'personal')))
)
BEGIN
    SELECT RAISE(ABORT, 'that name is already a thing or an alias of a thing in this drawer or in home: if they are the same thing, ask the owner to merge them with `kioku admin thing merge <a> <b>`');
END;

CREATE TRIGGER thing_alias_dated_by_database BEFORE INSERT ON thing_alias
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of an alias is put by the database: leave `at` out');
END;

CREATE TRIGGER thing_alias_keep BEFORE UPDATE OF id, alias, plain, memory, agent, at ON thing_alias
BEGIN
    SELECT RAISE(ABORT, 'an alias is not changed');
END;

-- The only change of an alias is the one a merge makes: it goes to the thing that its own thing was merged into.
CREATE TRIGGER thing_alias_moves_by_a_merge BEFORE UPDATE OF thing ON thing_alias
WHEN NEW.thing IS NOT OLD.thing
    AND NOT EXISTS (SELECT 1 FROM thing WHERE id = OLD.thing AND merged_into = NEW.thing)
BEGIN
    SELECT RAISE(ABORT, 'an alias moves to another thing only when its thing is merged into it: `kioku admin thing merge <a> <b>`');
END;

CREATE TRIGGER thing_alias_keep_delete BEFORE DELETE ON thing_alias
BEGIN
    SELECT RAISE(ABORT, 'an alias is not deleted');
END;

-- ---------------------------------------------------------------------------------------------------------------------
-- cable
-- ---------------------------------------------------------------------------------------------------------------------

CREATE TRIGGER cable_known_things BEFORE INSERT ON cable
WHEN NOT EXISTS (SELECT 1 FROM thing WHERE id = NEW.from_thing AND merged_into IS NULL)
    OR NOT EXISTS (SELECT 1 FROM thing WHERE id = NEW.to_thing AND merged_into IS NULL)
BEGIN
    SELECT RAISE(ABORT, 'a cable joins two things that exist and are not merged: say it with the one that stays'
        || ifnull((SELECT ' (thing ' || id || ' is now thing ' || merged_into || ')' FROM thing
                   WHERE id IN (NEW.from_thing, NEW.to_thing) AND merged_into IS NOT NULL LIMIT 1), ''));
END;

CREATE TRIGGER cable_born_live BEFORE INSERT ON cable
WHEN NEW.retired_at IS NOT NULL OR NEW.retired_by IS NOT NULL OR NEW.retired_from IS NOT NULL
    OR NEW.retired_phrase IS NOT NULL OR NEW.retired_phrase2 IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a cable is born live: it is retired later, with `kioku wire <number> --retire <a> <kind> <b>`');
END;

CREATE TRIGGER cable_by_a_writer BEFORE INSERT ON cable
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
    OR (NEW.paper IS NOT NULL AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'owner'))
    OR NEW.confirmed <> 0
BEGIN
    SELECT RAISE(ABORT, 'a cable is declared by an agent that is not a worker (a worker keeps it with `kioku jot`), a paper is the origin only when the owner declares it, and a cable is born not confirmed');
END;

CREATE TRIGGER cable_memory_is_current BEFORE INSERT ON cable
WHEN NEW.memory IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer
    WHERE m.id = NEW.memory AND m.state = 'current' AND d.class <> 'system')
BEGIN
    SELECT RAISE(ABORT, 'the memory ' || NEW.memory || ' does not exist, is not current or is internal: say the cable from a memory that is current');
END;

-- The phrase is copied as it is from the memory (the title, a line break and the body).
CREATE TRIGGER cable_phrase_is_in_the_memory BEFORE INSERT ON cable
WHEN NEW.memory IS NOT NULL AND (
    SELECT instr(m.title || char(10) || m.body, NEW.phrase) = 0
        OR (NEW.phrase2 IS NOT NULL AND instr(m.title || char(10) || m.body, NEW.phrase2) = 0)
    FROM memory AS m WHERE m.id = NEW.memory)
BEGIN
    SELECT RAISE(ABORT, 'the phrase of a cable is copied as it is from the title or the body of the memory: it is not there; copy it again, or say the cable with another phrase');
END;

-- The day of a cable from a memory is the day of the memory. The database cannot fill it in: the program puts it.
CREATE TRIGGER cable_said_on_is_the_memory_day BEFORE INSERT ON cable
WHEN NEW.memory IS NOT NULL
    AND NEW.said_on IS NOT (SELECT substr(created_at, 1, 10) FROM memory WHERE id = NEW.memory)
BEGIN
    SELECT RAISE(ABORT, 'the day of a cable from a memory is the day of the memory: leave it to `kioku wire`, which puts it');
END;

CREATE TRIGGER cable_personal BEFORE INSERT ON cable
WHEN (EXISTS (
        SELECT 1 FROM thing AS t JOIN drawer AS d ON d.id = t.drawer
        WHERE t.id IN (NEW.from_thing, NEW.to_thing) AND d.class = 'personal')
      AND NOT EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = NEW.memory AND d.class = 'personal'))
    OR (EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = NEW.memory AND d.class = 'personal')
        AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND personal = 1))
BEGIN
    SELECT RAISE(ABORT, 'what is personal does not cross: a cable with a personal thing comes from a personal memory, and a personal memory is said by who may write in the personal drawer');
END;

CREATE TRIGGER cable_tied_agent BEFORE INSERT ON cable
WHEN NEW.memory IS NOT NULL
    AND EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.agent)
    AND (NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN memory AS m ON m.drawer = a.drawer WHERE a.agent = NEW.agent AND m.id = NEW.memory)
         OR NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN thing AS t ON t.drawer = a.drawer WHERE a.agent = NEW.agent AND t.id = NEW.from_thing)
         OR NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN thing AS t ON t.drawer = a.drawer WHERE a.agent = NEW.agent AND t.id = NEW.to_thing))
BEGIN
    SELECT RAISE(ABORT, 'an agent tied to some drawers writes only in them: the memory and both things have to be in a drawer of yours');
END;

CREATE TRIGGER cable_dated_by_database BEFORE INSERT ON cable
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a cable is put by the database: leave `at` out');
END;

-- A cable keeps all it says. What can change is where it ends (a merge) and the columns of the retirement.
CREATE TRIGGER cable_keep BEFORE UPDATE OF id, kind, state, memory, paper, phrase, phrase2, said_on, agent, confirmed, at ON cable
BEGIN
    SELECT RAISE(ABORT, 'a cable is not changed: retire it with `kioku wire <number> --retire <a> <kind> <b>` and say the right one');
END;

-- The ends of a cable change only when the thing at that end was merged into the new one.
CREATE TRIGGER cable_moves_by_a_merge BEFORE UPDATE OF from_thing, to_thing ON cable
WHEN (NEW.from_thing IS NOT OLD.from_thing
        AND NOT EXISTS (SELECT 1 FROM thing WHERE id = OLD.from_thing AND merged_into = NEW.from_thing))
    OR (NEW.to_thing IS NOT OLD.to_thing
        AND NOT EXISTS (SELECT 1 FROM thing WHERE id = OLD.to_thing AND merged_into = NEW.to_thing))
BEGIN
    SELECT RAISE(ABORT, 'a cable changes an end only when the thing at that end is merged into the new one: `kioku admin thing merge <a> <b>`');
END;

-- Retiring: once, with the hour of the database, by a writer, and never a cable of a paper unless the owner does it. A
-- cable that a memory said is retired from another memory only with a phrase that is in that memory, and what is personal
-- does not cross in either direction.
CREATE TRIGGER cable_retire_once BEFORE UPDATE OF retired_at, retired_by, retired_from, retired_phrase, retired_phrase2 ON cable
WHEN OLD.retired_at IS NOT NULL
    OR NEW.retired_at IS NULL
    OR NEW.retired_at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    OR NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.retired_by AND kind <> 'worker')
    OR (OLD.paper IS NOT NULL AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.retired_by AND kind = 'owner'))
    OR (EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = OLD.memory AND d.class = 'personal')
        AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.retired_by AND personal = 1))
BEGIN
    SELECT RAISE(ABORT, 'a cable is retired once, with the hour of the database, by an agent that is not a worker; a cable of a paper is retired by the owner; a cable of a personal memory by who may write in the personal drawer');
END;

CREATE TRIGGER cable_retire_from_another_memory BEFORE UPDATE OF retired_from, retired_phrase, retired_phrase2 ON cable
WHEN NEW.retired_from IS NOT NULL AND (
    NOT EXISTS (
        SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer
        WHERE m.id = NEW.retired_from AND m.state = 'current' AND d.class <> 'system')
    OR (SELECT instr(m.title || char(10) || m.body, NEW.retired_phrase) = 0
            OR (NEW.retired_phrase2 IS NOT NULL AND instr(m.title || char(10) || m.body, NEW.retired_phrase2) = 0)
        FROM memory AS m WHERE m.id = NEW.retired_from)
    OR (EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = NEW.retired_from AND d.class = 'personal')
        <> EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = OLD.memory AND d.class = 'personal'))
    OR (EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = NEW.retired_from AND d.class = 'personal')
        AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.retired_by AND personal = 1))
    OR (EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.retired_by)
        AND NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN memory AS m ON m.drawer = a.drawer
                        WHERE a.agent = NEW.retired_by AND m.id = NEW.retired_from))
)
BEGIN
    SELECT RAISE(ABORT, 'a cable is retired from another memory only with a phrase that is in that memory (it is current and in a drawer you may write in), and what is personal does not cross');
END;

CREATE TRIGGER cable_retire_tied_agent BEFORE UPDATE OF retired_at ON cable
WHEN EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.retired_by)
    AND (NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN memory AS m ON m.drawer = a.drawer WHERE a.agent = NEW.retired_by AND m.id = OLD.memory)
         OR NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN thing AS t ON t.drawer = a.drawer WHERE a.agent = NEW.retired_by AND t.id = OLD.from_thing)
         OR NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN thing AS t ON t.drawer = a.drawer WHERE a.agent = NEW.retired_by AND t.id = OLD.to_thing))
BEGIN
    SELECT RAISE(ABORT, 'an agent tied to some drawers retires only cables that are in them');
END;

CREATE TRIGGER cable_keep_delete BEFORE DELETE ON cable
BEGIN
    SELECT RAISE(ABORT, 'a cable is not deleted: retire it with `kioku wire <number> --retire <a> <kind> <b>`');
END;

-- ---------------------------------------------------------------------------------------------------------------------
-- mention
-- ---------------------------------------------------------------------------------------------------------------------

CREATE TRIGGER mention_known BEFORE INSERT ON mention
WHEN NOT EXISTS (
        SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer
        WHERE m.id = NEW.memory AND m.state = 'current' AND d.class <> 'system')
    OR NOT EXISTS (SELECT 1 FROM thing WHERE id = NEW.thing AND merged_into IS NULL)
BEGIN
    SELECT RAISE(ABORT, 'a mention joins a memory that is current and not internal with a thing that exists and is not merged: say it with the one that stays');
END;

CREATE TRIGGER mention_born_live BEFORE INSERT ON mention
WHEN NEW.retired_at IS NOT NULL OR NEW.retired_by IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a mention is born live: it is retired when the only cable that held it is retired');
END;

CREATE TRIGGER mention_by_a_writer BEFORE INSERT ON mention
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
    OR (EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = NEW.memory AND d.class = 'personal')
        AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND personal = 1))
BEGIN
    SELECT RAISE(ABORT, 'a mention is said by an agent that is not a worker (a worker keeps it with `kioku jot`), and a personal memory by who may write in the personal drawer');
END;

CREATE TRIGGER mention_personal BEFORE INSERT ON mention
WHEN EXISTS (SELECT 1 FROM thing AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.thing AND d.class = 'personal')
    AND NOT EXISTS (SELECT 1 FROM memory AS m JOIN thing AS t ON t.drawer = m.drawer WHERE m.id = NEW.memory AND t.id = NEW.thing)
BEGIN
    SELECT RAISE(ABORT, 'what is personal does not cross: a personal thing is named only by a personal memory');
END;

CREATE TRIGGER mention_tied_agent BEFORE INSERT ON mention
WHEN EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.agent)
    AND (NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN memory AS m ON m.drawer = a.drawer WHERE a.agent = NEW.agent AND m.id = NEW.memory)
         OR NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN thing AS t ON t.drawer = a.drawer WHERE a.agent = NEW.agent AND t.id = NEW.thing))
BEGIN
    SELECT RAISE(ABORT, 'an agent tied to some drawers writes only in them: the memory and the thing have to be in a drawer of yours');
END;

CREATE TRIGGER mention_dated_by_database BEFORE INSERT ON mention
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a mention is put by the database: leave `at` out');
END;

CREATE TRIGGER mention_keep BEFORE UPDATE OF memory, agent, at ON mention
WHEN NEW.memory IS NOT OLD.memory OR NEW.agent IS NOT OLD.agent OR NEW.at IS NOT OLD.at
BEGIN
    SELECT RAISE(ABORT, 'a mention keeps its memory, who said it and when');
END;

-- The thing of a mention changes only when that thing is merged into the new one.
CREATE TRIGGER mention_moves_by_a_merge BEFORE UPDATE OF thing ON mention
WHEN NEW.thing IS NOT OLD.thing
    AND NOT EXISTS (SELECT 1 FROM thing WHERE id = OLD.thing AND merged_into = NEW.thing)
BEGIN
    SELECT RAISE(ABORT, 'a mention moves to another thing only when its thing is merged into it: `kioku admin thing merge <a> <b>`');
END;

-- A mention changes in three ways: it stops being only of a cable when a person says it by hand, it is retired when the
-- only cable that held it is retired (by a writer, with the hour of the database), and it comes back when it is said
-- again (to a thing that is not merged). What a person said by hand does not go back to being only of a cable.
CREATE TRIGGER mention_change_rules BEFORE UPDATE OF by_cable, retired_at, retired_by ON mention
WHEN (NEW.by_cable = 1 AND OLD.by_cable = 0)
    OR (NEW.retired_at IS NOT NULL AND OLD.retired_at IS NULL AND (
            NEW.by_cable = 0
            OR NEW.retired_at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            OR NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.retired_by AND kind <> 'worker')
            OR (EXISTS (SELECT 1 FROM memory AS m JOIN drawer AS d ON d.id = m.drawer WHERE m.id = OLD.memory AND d.class = 'personal')
                AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.retired_by AND personal = 1))
            OR (EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.retired_by)
                AND NOT EXISTS (SELECT 1 FROM agent_drawer AS a JOIN memory AS m ON m.drawer = a.drawer
                                WHERE a.agent = NEW.retired_by AND m.id = OLD.memory))))
    OR (NEW.retired_at IS NOT NULL AND OLD.retired_at IS NOT NULL
        AND (NEW.retired_at <> OLD.retired_at OR NEW.retired_by IS NOT OLD.retired_by))
    OR (NEW.retired_at IS NULL AND OLD.retired_at IS NOT NULL
        AND EXISTS (SELECT 1 FROM thing WHERE id = OLD.thing AND merged_into IS NOT NULL))
BEGIN
    SELECT RAISE(ABORT, 'a mention changes in three ways: it stops being only of a cable when a person says it by hand, it is retired by a writer when the only cable that held it is retired, and it comes back when it is said again; say it with kioku wire <number> --thing <name>');
END;

CREATE TRIGGER mention_keep_delete BEFORE DELETE ON mention
BEGIN
    SELECT RAISE(ABORT, 'a mention is not deleted');
END;

-- ---------------------------------------------------------------------------------------------------------------------
-- thing_move
-- ---------------------------------------------------------------------------------------------------------------------

CREATE TRIGGER thing_move_checks BEFORE INSERT ON thing_move
WHEN NOT EXISTS (SELECT 1 FROM thing WHERE id = NEW.thing AND merged_into IS NULL AND drawer = NEW.from_drawer)
    OR NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.from_drawer AND class NOT IN ('personal', 'system'))
    OR NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.to_drawer AND class NOT IN ('personal', 'system'))
    OR NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'owner')
BEGIN
    SELECT RAISE(ABORT, 'the owner moves a thing that exists, is not merged and is in the drawer it leaves, from a drawer of work to another one (never from or to the personal or the internal drawer): `kioku admin thing move <name> --to <drawer>`');
END;

CREATE TRIGGER thing_move_not_taken BEFORE INSERT ON thing_move
WHEN EXISTS (
    SELECT 1 FROM thing AS a JOIN thing AS b ON b.drawer = NEW.to_drawer AND b.plain = a.plain AND ifnull(b.kind, '') = ifnull(a.kind, '')
    WHERE a.id = NEW.thing)
BEGIN
    SELECT RAISE(ABORT, 'there is already a thing with that name and kind in the drawer it goes to: merge the two with `kioku admin thing merge <a> <b>`');
END;

CREATE TRIGGER thing_move_dated_by_database BEFORE INSERT ON thing_move
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a move is put by the database: leave `at` out');
END;

CREATE TRIGGER thing_move_applies AFTER INSERT ON thing_move
BEGIN
    UPDATE thing SET drawer = NEW.to_drawer WHERE id = NEW.thing;
END;

CREATE TRIGGER thing_move_keep BEFORE UPDATE ON thing_move
BEGIN
    SELECT RAISE(ABORT, 'a move is not changed');
END;

CREATE TRIGGER thing_move_keep_delete BEFORE DELETE ON thing_move
BEGIN
    SELECT RAISE(ABORT, 'a move is not deleted');
END;
