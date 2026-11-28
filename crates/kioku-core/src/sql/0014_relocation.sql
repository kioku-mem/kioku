-- Schema version 14: the tables task and event are rebuilt, so that a task can live in another drawer than the one
-- it was born in and the event table admits the action of a relocation. The rebuild follows the procedure of the
-- SQLite documentation for changing a table (page ALTER TABLE, section "Making Other Kinds Of Table Schema Changes"):
-- a new table with another name, the rows copied, the old table dropped, the new one renamed, and the indexes and
-- triggers of the table made again. The program runs this migration with foreign keys off and with
-- legacy_alter_table on (see migrate.rs), and checks that no foreign key is broken before it commits.
--
-- The triggers of the other tables that name task or event are not touched: with legacy_alter_table on, dropping and
-- renaming a table does not look into them, and they keep their text and their order.
--
-- SQLite runs first the trigger that was created last. Every trigger and index of the two tables is made again here,
-- in the order it had, so that the rules keep answering in the order they had. The rule about the form of an id was
-- a column constraint; it becomes the trigger task_id_has_a_form, made first, which is the one that answers last,
-- as the constraint did.

CREATE TABLE task_next (
    id TEXT NOT NULL PRIMARY KEY,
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
    name TEXT
        CONSTRAINT task_name_is_given CHECK (name IS NULL OR trim(name, ' ' || char(9, 10, 11, 12, 13)) <> '')
        CONSTRAINT task_name_has_its_limit CHECK (name IS NULL OR length(name) <= 32),
    description TEXT
        CONSTRAINT task_description_is_given CHECK (description IS NULL OR trim(description, ' ' || char(9, 10, 11, 12, 13)) <> '')
        CONSTRAINT task_description_has_its_limit CHECK (description IS NULL OR length(description) <= 600),
    edit INTEGER REFERENCES task_edit (id),
    handoff INTEGER REFERENCES task_handoff (id),
    idea INTEGER NOT NULL DEFAULT 0 CHECK (idea IN (0, 1, 2)),
    done_when TEXT
        CONSTRAINT task_done_when_is_given CHECK (done_when IS NULL OR trim(done_when, ' ' || char(9, 10, 11, 12, 13)) <> '')
        CONSTRAINT task_done_when_has_its_limit CHECK (done_when IS NULL OR length(done_when) <= 300),
    stuck TEXT
        CONSTRAINT task_stuck_is_given CHECK (stuck IS NULL OR trim(stuck, ' ' || char(9, 10, 11, 12, 13)) <> '')
        CONSTRAINT task_stuck_has_its_limit CHECK (stuck IS NULL OR length(stuck) <= 300),
    decision INTEGER REFERENCES memory (id),
    move INTEGER REFERENCES task_move (id),
    CONSTRAINT task_state_is_coherent CHECK (
        CASE state
            WHEN 'open' THEN holder IS NULL AND result IS NULL AND close_reason IS NULL AND proof IS NULL
            WHEN 'closed' THEN holder IS NOT NULL AND result IS NOT NULL AND close_reason IS NOT NULL
                AND (result = 'abandoned' OR proof IS NOT NULL)
            ELSE holder IS NOT NULL AND result IS NULL AND close_reason IS NULL AND proof IS NULL
        END
    )
) STRICT;

INSERT INTO task_next (
    id, uid, drawer, parent, title, why, state, result, holder, created_by, created_at, debt, proof, close_reason,
    note_floor, step, name, description, edit, handoff, idea, done_when, stuck, decision, move
)
SELECT
    id, uid, drawer, parent, title, why, state, result, holder, created_by, created_at, debt, proof, close_reason,
    note_floor, step, name, description, edit, handoff, idea, done_when, stuck, decision, move
FROM task;

DROP TABLE task;
ALTER TABLE task_next RENAME TO task;

CREATE INDEX task_drawer ON task (drawer, state);
CREATE INDEX task_parent ON task (parent) WHERE parent IS NOT NULL;
CREATE INDEX task_holder ON task (holder) WHERE holder IS NOT NULL;
CREATE INDEX task_decision ON task (decision) WHERE decision IS NOT NULL;

-- The rule about the form of the id of a task: its drawer, a dash and four lowercase letters or digits. It looks at
-- the birth only, because the id of a task does not change when the task changes drawer. It is the first trigger of
-- the table, so that it answers after the others, as the column constraint did.
CREATE TRIGGER task_id_has_a_form BEFORE INSERT ON task
WHEN length(NEW.id) <> length(NEW.drawer) + 5
    OR substr(NEW.id, 1, length(NEW.drawer) + 1) <> NEW.drawer || '-'
    OR substr(NEW.id, -4) GLOB '*[^a-z0-9]*'
BEGIN
    SELECT RAISE(ABORT, 'task_id_has_a_form: the id of a task is its drawer, a dash and four lowercase letters or digits');
END;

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

CREATE TRIGGER task_assign_uid AFTER INSERT ON task
BEGIN
    UPDATE task
    SET uid = (SELECT value FROM meta WHERE key = 'house_id') || '-' || NEW.id
    WHERE id = NEW.id;
END;

CREATE TRIGGER task_keep_delete BEFORE DELETE ON task
BEGIN
    SELECT RAISE(ABORT, 'a task cannot be deleted');
END;

CREATE TRIGGER task_index AFTER INSERT ON task
BEGIN
    INSERT INTO task_fts (title, why, notes, task) VALUES (NEW.title, NEW.why, '', NEW.id);
END;

CREATE TRIGGER task_text_index AFTER UPDATE OF title, why ON task
BEGIN
    UPDATE task_fts SET title = NEW.title, why = NEW.why WHERE task = NEW.id;
END;

CREATE TRIGGER task_keep BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND (
        NEW.id IS NOT OLD.id
        OR NEW.uid IS NOT OLD.uid
        OR NEW.drawer IS NOT OLD.drawer
        OR NEW.created_by IS NOT OLD.created_by
        OR NEW.created_at IS NOT OLD.created_at
        OR NEW.debt IS NOT OLD.debt
    )
BEGIN
    SELECT RAISE(ABORT, 'a task keeps its drawer, author and date');
END;

CREATE TRIGGER task_text_by_edits BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND (
        NEW.title IS NOT OLD.title
        OR NEW.why IS NOT OLD.why
        OR NEW.description IS NOT OLD.description
        OR NEW.name IS NOT OLD.name
        OR NEW.edit IS NOT OLD.edit
    )
    AND NOT (
        NEW.edit IS NOT OLD.edit
        AND NEW.edit = (SELECT max(id) FROM task_edit)
        AND EXISTS (
            SELECT 1 FROM task_edit AS e
            WHERE e.id = NEW.edit
                AND e.task = OLD.id
                AND e.title IS NEW.title
                AND e.why IS NEW.why
                AND e.description IS NEW.description
                AND e.name IS NEW.name
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'a task changes its title, reason, description or name only through kioku edit');
END;

CREATE TRIGGER task_not_a_twin BEFORE INSERT ON task
WHEN EXISTS (
    SELECT 1 FROM task AS other
    WHERE other.drawer = NEW.drawer
        AND other.state <> 'closed'
        AND other.idea = NEW.idea
        AND other.title_key = NEW.title_key
        AND (other.parent IS NEW.parent OR other.parent IS NULL OR NEW.parent IS NULL)
        AND other.id IS NOT NEW.parent
)
BEGIN
    SELECT RAISE(ABORT, 'the same task is already alive: ' || (
        SELECT other.id FROM task AS other
        WHERE other.drawer = NEW.drawer
            AND other.state <> 'closed'
            AND other.idea = NEW.idea
            AND other.title_key = NEW.title_key
            AND (other.parent IS NEW.parent OR other.parent IS NULL OR NEW.parent IS NULL)
            AND other.id IS NOT NEW.parent
        ORDER BY other.id LIMIT 1
    ));
END;

CREATE TRIGGER task_born_with_a_current_decision BEFORE INSERT ON task
WHEN NEW.decision IS NOT NULL AND NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.decision AND state = 'current')
BEGIN
    SELECT RAISE(ABORT,
        'a task comes only from a memory that counts today: memory #' || NEW.decision
        || coalesce((SELECT ' is ' || state FROM memory WHERE id = NEW.decision), ' does not exist')
        || coalesce('; the one that counts today is #' || (
            WITH RECURSIVE chain (id) AS (
                SELECT NEW.decision
                UNION ALL
                SELECT s.new FROM supersession AS s JOIN chain ON s.old = chain.id
            )
            SELECT id FROM chain WHERE id <> NEW.decision AND NOT EXISTS (SELECT 1 FROM supersession WHERE old = chain.id)
        ), ''));
END;

CREATE TRIGGER task_born_unstuck BEFORE INSERT ON task
WHEN NEW.stuck IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a task is born without a stuck mark; mark it with kioku stuck');
END;

CREATE TRIGGER task_opened_event AFTER INSERT ON task
BEGIN
    INSERT INTO event (agent, action, task) VALUES (NEW.created_by, 'opened', NEW.id);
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
        OR NEW.handoff IS NOT OLD.handoff
        OR NEW.move IS NOT OLD.move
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
    AND NOT (
        NEW.handoff IS NOT OLD.handoff
        AND NEW.handoff = (SELECT max(id) FROM task_handoff)
        AND NEW.state = 'parked'
        AND EXISTS (
            SELECT 1 FROM task_handoff AS h
            WHERE h.id = NEW.handoff AND h.task = OLD.id AND h.to_agent = NEW.holder
        )
        AND NEW.result IS OLD.result
        AND NEW.close_reason IS OLD.close_reason
        AND NEW.proof IS OLD.proof
        AND NEW.parent IS OLD.parent
        AND NEW.note_floor IS OLD.note_floor
        AND NEW.step IS OLD.step
    )
    AND NOT (
        NEW.move IS NOT OLD.move
        AND NEW.move IS (SELECT max(id) FROM task_move)
        AND NEW.parent IS NOT OLD.parent
        AND EXISTS (
            SELECT 1 FROM task_move AS m
            WHERE m.id = NEW.move AND m.task = OLD.id AND m.to_parent = NEW.parent
        )
        AND NEW.state IS OLD.state
        AND NEW.holder IS OLD.holder
        AND NEW.result IS OLD.result
        AND NEW.close_reason IS OLD.close_reason
        AND NEW.proof IS OLD.proof
        AND NEW.note_floor IS OLD.note_floor
        AND NEW.step IS OLD.step
        AND NEW.handoff IS OLD.handoff
    )
BEGIN
    SELECT RAISE(ABORT, 'a task changes state only through its steps or a handing over');
END;

CREATE TRIGGER task_idea_keep BEFORE UPDATE ON task
WHEN NEW.idea IS NOT OLD.idea
BEGIN
    SELECT RAISE(ABORT, 'the idea mark of a task cannot change');
END;

CREATE TRIGGER task_done_when_by_edits BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND NEW.done_when IS NOT OLD.done_when
    AND NOT (
        NEW.edit IS NOT OLD.edit
        AND NEW.edit = (SELECT max(id) FROM task_edit)
        AND EXISTS (
            SELECT 1 FROM task_edit AS e
            WHERE e.id = NEW.edit AND e.task = OLD.id AND e.done_when IS NEW.done_when
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'a task changes its done-when only through kioku edit');
END;

CREATE TRIGGER task_decision_by_edits BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND NEW.decision IS NOT OLD.decision
    AND NOT (
        NEW.edit IS NOT OLD.edit
        AND NEW.edit = (SELECT max(id) FROM task_edit)
        AND EXISTS (
            SELECT 1 FROM task_edit AS e
            WHERE e.id = NEW.edit AND e.task = OLD.id AND e.decision IS NEW.decision
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'a task changes the memory it comes from only through kioku edit');
END;

CREATE TRIGGER task_stuck_by_markings BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND NEW.stuck IS NOT OLD.stuck
    AND NOT EXISTS (
        SELECT 1 FROM task_stuck
        WHERE id = (SELECT max(id) FROM task_stuck) AND task = OLD.id AND missing IS NEW.stuck
    )
BEGIN
    SELECT RAISE(ABORT, 'a task is marked stuck or cleared only through kioku stuck');
END;

CREATE TRIGGER task_parent_by_moves BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND NEW.parent IS NOT OLD.parent
    AND NEW.step IS OLD.step
    AND NOT (
        NEW.move IS NOT OLD.move
        AND NEW.move IS (SELECT max(id) FROM task_move)
        AND EXISTS (
            SELECT 1 FROM task_move AS m
            WHERE m.id = NEW.move AND m.task = OLD.id AND m.to_parent = NEW.parent
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'a task changes its parent only through kioku move');
END;

-- The event table, with the action of a relocation.
CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (
        action IN (
            'saved', 'superseded', 'linked', 'jotted', 'reviewed',
            'opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed',
            'pinned', 'asked', 'stuck', 'unstuck',
            'child_out', 'child_in', 'after_added', 'after_dropped',
            'relocated'
        )
    ),
    memory INTEGER REFERENCES memory (id),
    detail TEXT,
    task TEXT REFERENCES task (id),
    step INTEGER REFERENCES task_step (id),
    note INTEGER REFERENCES task_note (id),
    CONSTRAINT event_task_is_named CHECK (
        (action IN (
            'opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed', 'asked',
            'stuck', 'unstuck', 'child_out', 'child_in', 'after_added', 'after_dropped',
            'relocated'
        )) = (task IS NOT NULL)
    )
) STRICT;

INSERT INTO event_next (id, at, agent, action, memory, detail, task, step, note)
SELECT id, at, agent, action, memory, detail, task, step, note FROM event;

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

CREATE TRIGGER event_asked_has_its_text BEFORE INSERT ON event
WHEN NEW.action = 'asked'
    AND NEW.detail IS NOT 'quiet for a while: is this task dead? close it or leave a note'
BEGIN
    SELECT RAISE(ABORT, 'a question about a quiet task is written only by kioku idle, with its own text');
END;

CREATE TRIGGER event_asked_dated_by_database BEFORE INSERT ON event
WHEN NEW.action = 'asked'
    AND NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a question is set by the database');
END;

CREATE TRIGGER event_asked_not_by_a_worker BEFORE INSERT ON event
WHEN NEW.action = 'asked'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker only looks at quiet tasks; it does not ask about them');
END;

CREATE TRIGGER event_asked_personal_needs_permission BEFORE INSERT ON event
WHEN NEW.action = 'asked'
    AND (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;
