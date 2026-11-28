-- Schema version 5: tasks. A task is born open, is taken, parked with a note, closed with a reason and, when it
-- is done, a proof, and reopened. Its state is never written by hand: every change is a row of task_step, the
-- database checks the step and applies it, and a writer that skips the program is refused like any other. Each
-- thing that happens to a task leaves one event.

CREATE TABLE task (
    id TEXT NOT NULL PRIMARY KEY
        CONSTRAINT task_id_has_a_form CHECK (
            length(id) = length(drawer) + 5
            AND substr(id, 1, length(drawer) + 1) = drawer || '-'
            AND substr(id, -4) NOT GLOB '*[^a-z0-9]*'
        ),
    uid TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    drawer TEXT NOT NULL REFERENCES drawer (id),
    parent TEXT REFERENCES task (id),
    title TEXT NOT NULL
        CONSTRAINT task_title_is_given CHECK (trim(title, ' ' || char(9, 10, 11, 12, 13)) <> ''),
    title_key TEXT GENERATED ALWAYS AS (
        trim(lower(replace(replace(replace(replace(replace(replace(replace(replace(replace(replace(replace(replace(replace(title, char(9), ' '), char(10), ' '), char(11), ' '), char(12), ' '), char(13), ' '), '  ', ' '), '  ', ' '), '  ', ' '), '  ', ' '), '  ', ' '), '  ', ' '), '  ', ' '), '  ', ' ')), ' ')
    ) VIRTUAL,
    why TEXT NOT NULL
        CONSTRAINT task_why_is_given CHECK (trim(why, ' ' || char(9, 10, 11, 12, 13)) <> ''),
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'active', 'parked', 'closed')),
    result TEXT CHECK (result IN ('done', 'abandoned')),
    holder TEXT REFERENCES agent (name),
    created_by TEXT NOT NULL REFERENCES agent (name),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_date_has_a_form CHECK (
            created_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        ),
    debt INTEGER NOT NULL DEFAULT 0 CHECK (debt IN (0, 1)),
    proof TEXT,
    close_reason TEXT,
    note_floor INTEGER NOT NULL DEFAULT 0,
    step INTEGER REFERENCES task_step (id),
    CONSTRAINT task_state_is_coherent CHECK (
        CASE state
            WHEN 'open' THEN holder IS NULL AND result IS NULL AND close_reason IS NULL AND proof IS NULL
            WHEN 'closed' THEN holder IS NOT NULL AND result IS NOT NULL AND close_reason IS NOT NULL
                AND (result = 'abandoned' OR proof IS NOT NULL)
            ELSE holder IS NOT NULL AND result IS NULL AND close_reason IS NULL AND proof IS NULL
        END
    )
) STRICT;

CREATE INDEX task_drawer ON task (drawer, state);
CREATE INDEX task_parent ON task (parent) WHERE parent IS NOT NULL;
CREATE INDEX task_holder ON task (holder) WHERE holder IS NOT NULL;

-- Every change of state, as a row: who did what to which task. The database checks the step and applies it.
CREATE TABLE task_step (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL
        CONSTRAINT task_step_action_is_known CHECK (action IN ('take', 'park', 'close', 'reopen')),
    note TEXT,
    result TEXT CHECK (result IS NULL OR result IN ('done', 'abandoned')),
    reason TEXT,
    proof TEXT,
    children_to TEXT REFERENCES task (id),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_step_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX task_step_task ON task_step (task);

-- The notes of a task. The note that parks a task is a note marked as such, written by the step that parks it.
CREATE TABLE task_note (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    author TEXT NOT NULL REFERENCES agent (name),
    text TEXT NOT NULL
        CONSTRAINT task_note_text_is_not_empty CHECK (trim(text, ' ' || char(9, 10, 11, 12, 13)) <> ''),
    parking INTEGER NOT NULL DEFAULT 0 CHECK (parking IN (0, 1)),
    step INTEGER REFERENCES task_step (id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_note_date_has_a_form CHECK (
            created_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX task_note_task ON task_note (task, id);

-- The event table is rebuilt again: the events of a task need room, and they point at their task, step or note.
-- The triggers that write to it go first and come back after the rebuild.
DROP TRIGGER memory_saved_event;
DROP TRIGGER supersession_event;
DROP TRIGGER link_event;
DROP TRIGGER jot_event;
DROP TRIGGER jot_review_event;

CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (
        action IN (
            'saved', 'superseded', 'linked', 'jotted', 'reviewed',
            'opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved'
        )
    ),
    memory INTEGER REFERENCES memory (id),
    detail TEXT,
    task TEXT REFERENCES task (id),
    step INTEGER REFERENCES task_step (id),
    note INTEGER REFERENCES task_note (id),
    CONSTRAINT event_task_is_named CHECK (
        (action IN ('opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved')) = (task IS NOT NULL)
    )
) STRICT;

INSERT INTO event_next (id, at, agent, action, memory, detail)
SELECT id, at, agent, action, memory, detail FROM event;

DROP TABLE event;
ALTER TABLE event_next RENAME TO event;

CREATE INDEX event_memory ON event (memory);
CREATE INDEX event_task ON event (task) WHERE task IS NOT NULL;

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

CREATE TRIGGER jot_event AFTER INSERT ON jot
BEGIN
    INSERT INTO event (agent, action, detail) VALUES (NEW.author, 'jotted', 'jot #' || NEW.id);
END;

CREATE TRIGGER jot_review_event AFTER UPDATE ON jot
WHEN OLD.state = 'unverified' AND NEW.state <> OLD.state
BEGIN
    INSERT INTO event (agent, action, detail)
    VALUES (NEW.reviewed_by, 'reviewed', 'jot #' || NEW.id || ' ' || NEW.state);
END;

-- A task is born open, with nobody holding it, by an agent that exists and is not a worker, in a drawer that exists.
CREATE TRIGGER task_known_drawer BEFORE INSERT ON task
WHEN NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer');
END;

CREATE TRIGGER task_known_agent BEFORE INSERT ON task
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.created_by)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_not_by_a_worker BEFORE INSERT ON task
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.created_by AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot open a task; it leaves a jot instead');
END;

CREATE TRIGGER task_personal_needs_permission BEFORE INSERT ON task
WHEN (SELECT class FROM drawer WHERE id = NEW.drawer) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.created_by AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

CREATE TRIGGER task_born_open BEFORE INSERT ON task
WHEN NEW.state <> 'open'
    OR NEW.holder IS NOT NULL
    OR NEW.result IS NOT NULL
    OR NEW.proof IS NOT NULL
    OR NEW.close_reason IS NOT NULL
    OR NEW.step IS NOT NULL
    OR NEW.note_floor <> 0
BEGIN
    SELECT RAISE(ABORT, 'a task is born open, with nobody holding it');
END;

CREATE TRIGGER task_uid_is_assigned BEFORE INSERT ON task
WHEN NEW.uid LIKE '%-%'
BEGIN
    SELECT RAISE(ABORT, 'the global id is assigned by the database');
END;

CREATE TRIGGER task_debt_has_a_parent BEFORE INSERT ON task
WHEN NEW.debt = 1 AND NEW.parent IS NULL
BEGIN
    SELECT RAISE(ABORT, 'a debt is a child task: it needs a parent');
END;

CREATE TRIGGER task_known_parent BEFORE INSERT ON task
WHEN NEW.parent IS NOT NULL AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.parent)
BEGIN
    SELECT RAISE(ABORT, 'unknown parent task');
END;

CREATE TRIGGER task_parent_same_drawer BEFORE INSERT ON task
WHEN NEW.parent IS NOT NULL AND (SELECT drawer FROM task WHERE id = NEW.parent) <> NEW.drawer
BEGIN
    SELECT RAISE(ABORT, 'a child task lives in the drawer of its parent');
END;

-- The same task cannot live twice: the same text, in the same drawer, in the same place of the tree. The parent
-- of a task is not the same task as the task. The program compares whole words; the database compares the text
-- without capitals or extra spaces.
CREATE TRIGGER task_not_a_twin BEFORE INSERT ON task
WHEN EXISTS (
    SELECT 1 FROM task AS other
    WHERE other.drawer = NEW.drawer
        AND other.state <> 'closed'
        AND other.title_key = NEW.title_key
        AND (other.parent IS NEW.parent OR other.parent IS NULL OR NEW.parent IS NULL)
        AND other.id IS NOT NEW.parent
)
BEGIN
    SELECT RAISE(ABORT, 'the same task is already alive: ' || (
        SELECT other.id FROM task AS other
        WHERE other.drawer = NEW.drawer
            AND other.state <> 'closed'
            AND other.title_key = NEW.title_key
            AND (other.parent IS NEW.parent OR other.parent IS NULL OR NEW.parent IS NULL)
            AND other.id IS NOT NEW.parent
        ORDER BY other.id LIMIT 1
    ));
END;

CREATE TRIGGER task_assign_uid AFTER INSERT ON task
BEGIN
    UPDATE task
    SET uid = (SELECT value FROM meta WHERE key = 'house_id') || '-' || NEW.id
    WHERE id = NEW.id;
END;

CREATE TRIGGER task_opened_event AFTER INSERT ON task
BEGIN
    INSERT INTO event (agent, action, task) VALUES (NEW.created_by, 'opened', NEW.id);
END;

-- A task keeps its title, reason, drawer, author and date, and is never deleted. Its state moves only when a
-- step is applied: the update must carry the number of the newest step, and that step must be the task's own, or
-- the one of its parent that sends its children elsewhere.
CREATE TRIGGER task_keep BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND (
        NEW.id IS NOT OLD.id
        OR NEW.uid IS NOT OLD.uid
        OR NEW.drawer IS NOT OLD.drawer
        OR NEW.title IS NOT OLD.title
        OR NEW.why IS NOT OLD.why
        OR NEW.created_by IS NOT OLD.created_by
        OR NEW.created_at IS NOT OLD.created_at
        OR NEW.debt IS NOT OLD.debt
    )
BEGIN
    SELECT RAISE(ABORT, 'a task keeps its title, reason, drawer, author and date');
END;

CREATE TRIGGER task_state_by_steps BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND (
        NEW.state IS NOT OLD.state
        OR NEW.holder IS NOT OLD.holder
        OR NEW.result IS NOT OLD.result
        OR NEW.close_reason IS NOT OLD.close_reason
        OR NEW.proof IS NOT OLD.proof
        OR NEW.parent IS NOT OLD.parent
        OR NEW.note_floor IS NOT OLD.note_floor
        OR NEW.step IS NOT OLD.step
    )
    AND NOT (
        NEW.step IS NOT OLD.step
        AND NEW.step = (SELECT max(id) FROM task_step)
        AND (
            (SELECT task FROM task_step WHERE id = NEW.step) = OLD.id
            OR EXISTS (
                SELECT 1 FROM task_step AS s
                WHERE s.id = NEW.step
                    AND s.action = 'close'
                    AND s.task = OLD.parent
                    AND s.children_to = NEW.parent
                    AND OLD.state <> 'closed'
            )
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'a task changes state only through its steps');
END;

CREATE TRIGGER task_keep_delete BEFORE DELETE ON task
BEGIN
    SELECT RAISE(ABORT, 'a task cannot be deleted');
END;

-- A step is made by an agent that exists, is not a worker, and may write in the drawer of the task.
CREATE TRIGGER task_step_known_task BEFORE INSERT ON task_step
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_step_known_agent BEFORE INSERT ON task_step
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_step_not_by_a_worker BEFORE INSERT ON task_step
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot change a task; it leaves a jot instead');
END;

CREATE TRIGGER task_step_personal_needs_permission BEFORE INSERT ON task_step
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

-- A closed task takes one step: being reopened. A task that another agent holds takes none from anybody else.
CREATE TRIGGER task_step_closed_only_reopens BEFORE INSERT ON task_step
WHEN NEW.action <> 'reopen' AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a closed task changes only by reopening it: kioku reopen');
END;

CREATE TRIGGER task_step_held_by_other BEFORE INSERT ON task_step
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

-- Taking: from open, or from parked by the same agent; one active task for each agent in each drawer.
CREATE TRIGGER task_step_already_active BEFORE INSERT ON task_step
WHEN NEW.action = 'take'
    AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'active' AND holder = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'the task is already active');
END;

CREATE TRIGGER task_step_one_active BEFORE INSERT ON task_step
WHEN NEW.action = 'take'
    AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (
        SELECT 1 FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
    )
BEGIN
    SELECT RAISE(ABORT, 'the agent already holds an active task in this drawer: ' || (
        SELECT mine.id FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
        ORDER BY mine.id LIMIT 1
    ));
END;

-- Parking: only the task that the agent holds active, and always with a note.
CREATE TRIGGER task_step_park_needs_active BEFORE INSERT ON task_step
WHEN NEW.action = 'park'
    AND EXISTS (
        SELECT 1 FROM task
        WHERE id = NEW.task AND (state = 'open' OR (state = 'parked' AND holder = NEW.agent))
    )
BEGIN
    SELECT RAISE(ABORT, 'only an active task can be parked');
END;

CREATE TRIGGER task_step_park_needs_a_note BEFORE INSERT ON task_step
WHEN NEW.action = 'park' AND trim(coalesce(NEW.note, ''), ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a parking note is required');
END;

-- Closing: a result, a reason, and for done a proof with the form of a commit, a memory or a file. The first
-- three rules are exclusive, so the message says the first thing that is missing.
CREATE TRIGGER task_step_close_needs_a_result BEFORE INSERT ON task_step
WHEN NEW.action = 'close' AND (NEW.result IS NULL OR NEW.result NOT IN ('done', 'abandoned'))
BEGIN
    SELECT RAISE(ABORT, 'a task is closed as done or abandoned');
END;

CREATE TRIGGER task_step_close_needs_a_reason BEFORE INSERT ON task_step
WHEN NEW.action = 'close' AND NEW.result IN ('done', 'abandoned')
    AND trim(coalesce(NEW.reason, ''), ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a closing reason is required');
END;

CREATE TRIGGER task_step_close_needs_a_proof BEFORE INSERT ON task_step
WHEN NEW.action = 'close' AND NEW.result IN ('done', 'abandoned')
    AND trim(coalesce(NEW.reason, ''), ' ' || char(9, 10, 11, 12, 13)) <> ''
    AND (
        (NEW.result = 'done' AND NEW.proof IS NULL)
        OR (
            NEW.proof IS NOT NULL
            AND NOT (
                (NEW.proof GLOB 'commit *' AND length(NEW.proof) BETWEEN 14 AND 71
                    AND substr(NEW.proof, 8) NOT GLOB '*[^0-9A-Za-z]*')
                OR (NEW.proof GLOB 'memory #[0-9]*' AND length(NEW.proof) BETWEEN 9 AND 26
                    AND substr(NEW.proof, 9) NOT GLOB '*[^0-9]*')
                OR NEW.proof GLOB 'path /?*'
            )
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'a done task needs a proof, and any proof has the form commit <hash>, memory #<number> or path <file>');
END;

CREATE TRIGGER task_step_done_needs_closed_children BEFORE INSERT ON task_step
WHEN NEW.action = 'close' AND NEW.result = 'done' AND NEW.children_to IS NULL
    AND EXISTS (SELECT 1 FROM task WHERE parent = NEW.task AND state <> 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a task with live children cannot be closed as done: children ' || (
        SELECT group_concat(id, ', ' ORDER BY id) FROM task WHERE parent = NEW.task AND state <> 'closed'
    ));
END;

-- The children of a task go to another parent only when the task is abandoned, and the other parent is alive, in
-- the same drawer, and neither the task nor inside it.
CREATE TRIGGER task_step_children_to_only_abandoned BEFORE INSERT ON task_step
WHEN NEW.children_to IS NOT NULL AND NOT (NEW.action = 'close' AND NEW.result = 'abandoned')
BEGIN
    SELECT RAISE(ABORT, 'the children of a task move only when it is closed as abandoned');
END;

CREATE TRIGGER task_step_children_to_a_place BEFORE INSERT ON task_step
WHEN NEW.children_to IS NOT NULL AND NEW.action = 'close' AND NEW.result = 'abandoned'
    AND (
        NOT EXISTS (
            SELECT 1 FROM task AS place JOIN task AS closing ON closing.id = NEW.task
            WHERE place.id = NEW.children_to
                AND place.state <> 'closed'
                AND place.drawer = closing.drawer
                AND place.id <> closing.id
        )
        OR EXISTS (
            WITH RECURSIVE inside (id) AS (
                SELECT t.id FROM task AS t WHERE t.parent = NEW.task
                UNION
                SELECT t.id FROM task AS t JOIN inside AS i ON t.parent = i.id
            )
            SELECT 1 FROM inside WHERE inside.id = NEW.children_to
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'the children go to a live task of the same drawer that is neither the task nor inside it');
END;

-- Reopening: a closed task, by the agent who closed it, with a reason, when no task that is the same lives.
CREATE TRIGGER task_step_reopen_needs_closed BEFORE INSERT ON task_step
WHEN NEW.action = 'reopen' AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state <> 'closed')
BEGIN
    SELECT RAISE(ABORT, 'only a closed task can be reopened; this one is not closed');
END;

CREATE TRIGGER task_step_reopen_by_the_closer BEFORE INSERT ON task_step
WHEN NEW.action = 'reopen'
    AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed' AND holder <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a task is reopened by the agent who closed it: ' || (SELECT holder FROM task WHERE id = NEW.task));
END;

CREATE TRIGGER task_step_reopen_needs_a_reason BEFORE INSERT ON task_step
WHEN NEW.action = 'reopen'
    AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed' AND holder = NEW.agent)
    AND trim(coalesce(NEW.reason, ''), ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a reason is required to reopen a task');
END;

CREATE TRIGGER task_step_reopen_no_twin BEFORE INSERT ON task_step
WHEN NEW.action = 'reopen'
    AND trim(coalesce(NEW.reason, ''), ' ' || char(9, 10, 11, 12, 13)) <> ''
    AND EXISTS (
        SELECT 1 FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND me.state = 'closed' AND me.holder = NEW.agent
            AND other.state <> 'closed'
            AND other.id <> me.id
            AND other.title_key = me.title_key
            AND (other.parent IS me.parent OR other.parent IS NULL OR me.parent IS NULL)
            AND other.id IS NOT me.parent
    )
BEGIN
    SELECT RAISE(ABORT, 'the same task is already alive: ' || (
        SELECT other.id FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND other.state <> 'closed'
            AND other.id <> me.id
            AND other.title_key = me.title_key
            AND (other.parent IS me.parent OR other.parent IS NULL OR me.parent IS NULL)
            AND other.id IS NOT me.parent
        ORDER BY other.id LIMIT 1
    ));
END;

-- A step that passes is applied to the task: the task takes the number of the step, which is the key that the
-- guard above asks for.
CREATE TRIGGER task_step_applies_take AFTER INSERT ON task_step
WHEN NEW.action = 'take'
BEGIN
    UPDATE task SET state = 'active', holder = NEW.agent, step = NEW.id WHERE id = NEW.task;
END;

CREATE TRIGGER task_step_applies_park AFTER INSERT ON task_step
WHEN NEW.action = 'park'
BEGIN
    UPDATE task SET state = 'parked', step = NEW.id WHERE id = NEW.task;
END;

CREATE TRIGGER task_step_writes_the_parking_note AFTER INSERT ON task_step
WHEN NEW.action = 'park'
BEGIN
    INSERT INTO task_note (task, author, text, parking, step)
    VALUES (NEW.task, NEW.agent, NEW.note, 1, NEW.id);
END;

CREATE TRIGGER task_step_applies_close AFTER INSERT ON task_step
WHEN NEW.action = 'close'
BEGIN
    UPDATE task
    SET state = 'closed', result = NEW.result, holder = NEW.agent, close_reason = NEW.reason,
        proof = NEW.proof, step = NEW.id
    WHERE id = NEW.task;
END;

CREATE TRIGGER task_step_moves_the_children AFTER INSERT ON task_step
WHEN NEW.action = 'close' AND NEW.children_to IS NOT NULL
BEGIN
    INSERT INTO event (agent, action, task, step, detail)
    SELECT NEW.agent, 'moved', id, NEW.id, 'from ' || NEW.task || ' to ' || NEW.children_to
    FROM task WHERE parent = NEW.task AND state <> 'closed';
    UPDATE task SET parent = NEW.children_to, step = NEW.id
    WHERE parent = NEW.task AND state <> 'closed';
END;

CREATE TRIGGER task_step_applies_reopen AFTER INSERT ON task_step
WHEN NEW.action = 'reopen'
BEGIN
    UPDATE task
    SET state = 'open', holder = NULL, result = NULL, proof = NULL, close_reason = NULL,
        note_floor = (SELECT coalesce(max(id), 0) FROM task_note), step = NEW.id
    WHERE id = NEW.task;
END;

CREATE TRIGGER task_step_event AFTER INSERT ON task_step
WHEN NEW.action <> 'park'
BEGIN
    INSERT INTO event (agent, action, task, step)
    VALUES (
        NEW.agent,
        CASE NEW.action WHEN 'take' THEN 'taken' WHEN 'close' THEN 'closed' ELSE 'reopened' END,
        NEW.task,
        NEW.id
    );
END;

CREATE TRIGGER task_step_keep BEFORE UPDATE ON task_step
BEGIN
    SELECT RAISE(ABORT, 'a task step cannot be changed');
END;

CREATE TRIGGER task_step_keep_delete BEFORE DELETE ON task_step
BEGIN
    SELECT RAISE(ABORT, 'a task step cannot be deleted');
END;

-- A note is written by an agent that exists and is not a worker, on a task that exists. A parking note comes only
-- from the step that parks.
CREATE TRIGGER task_note_known_task BEFORE INSERT ON task_note
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_note_known_author BEFORE INSERT ON task_note
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.author)
BEGIN
    SELECT RAISE(ABORT, 'unknown author');
END;

CREATE TRIGGER task_note_not_by_a_worker BEFORE INSERT ON task_note
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.author AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot write a task note; it leaves a jot instead');
END;

CREATE TRIGGER task_note_personal_needs_permission BEFORE INSERT ON task_note
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.author AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

CREATE TRIGGER task_note_parking_needs_its_step BEFORE INSERT ON task_note
WHEN (NEW.parking = 1 AND NOT EXISTS (
        SELECT 1 FROM task_step
        WHERE id = NEW.step AND action = 'park' AND task = NEW.task AND agent = NEW.author AND note = NEW.text
    ))
    OR (NEW.parking = 0 AND NEW.step IS NOT NULL)
BEGIN
    SELECT RAISE(ABORT, 'a parking note comes only from parking the task, and a loose note has no step');
END;

CREATE TRIGGER task_note_event AFTER INSERT ON task_note
BEGIN
    INSERT INTO event (agent, action, task, step, note)
    VALUES (NEW.author, CASE NEW.parking WHEN 1 THEN 'parked' ELSE 'noted' END, NEW.task, NEW.step, NEW.id);
END;

CREATE TRIGGER task_note_keep BEFORE UPDATE ON task_note
BEGIN
    SELECT RAISE(ABORT, 'a task note cannot be changed');
END;

CREATE TRIGGER task_note_keep_delete BEFORE DELETE ON task_note
BEGIN
    SELECT RAISE(ABORT, 'a task note cannot be deleted');
END;
