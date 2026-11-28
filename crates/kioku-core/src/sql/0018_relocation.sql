-- Schema version 18: the tables task and event are rebuilt, so that a task can live in another drawer than the one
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
-- with the text it has in schema 17 and in the order it had, so that the rules keep answering in the order they had.
-- The rule about the form of an id was a column constraint; it becomes the trigger task_id_has_a_form, made first,
-- which is the one that answers last, as the constraint did.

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
    for_owner INTEGER NOT NULL DEFAULT 0 CHECK (for_owner IN (0, 1)),
    area INTEGER NOT NULL DEFAULT 0 CHECK (area IN (0, 1)),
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
    note_floor, step, name, description, edit, handoff, idea, done_when, stuck, decision, move, for_owner, area
)
SELECT
    id, uid, drawer, parent, title, why, state, result, holder, created_by, created_at, debt, proof, close_reason,
    note_floor, step, name, description, edit, handoff, idea, done_when, stuck, decision, move, for_owner, area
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

CREATE TRIGGER task_assign_uid AFTER INSERT ON task
BEGIN
    UPDATE task
    SET uid = (SELECT value FROM meta WHERE key = 'house_id') || '-' || NEW.id
    WHERE id = NEW.id;
END;

CREATE TRIGGER task_index AFTER INSERT ON task
BEGIN
    INSERT INTO task_fts (title, why, notes, task) VALUES (NEW.title, NEW.why, '', NEW.id);
END;

CREATE TRIGGER task_text_index AFTER UPDATE OF title, why ON task
BEGIN
    UPDATE task_fts SET title = NEW.title, why = NEW.why WHERE task = NEW.id;
END;

-- The drawer of a task changes only with the row of a relocation that says so: the newest row, for this task, from
-- the drawer it lives in to the drawer it goes to.
CREATE TRIGGER task_keep BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND (
        NEW.id IS NOT OLD.id
        OR NEW.uid IS NOT OLD.uid
        OR (
            NEW.drawer IS NOT OLD.drawer
            AND NOT EXISTS (
                SELECT 1 FROM relocation_row AS r
                WHERE r.id = (SELECT max(id) FROM relocation_row)
                    AND r.kind = 'task' AND r.item = OLD.id
                    AND r.from_drawer = OLD.drawer AND r.to_drawer = NEW.drawer
            )
        )
        OR NEW.created_by IS NOT OLD.created_by
        OR NEW.created_at IS NOT OLD.created_at
        OR NEW.debt IS NOT OLD.debt
    )
BEGIN
    SELECT RAISE(ABORT, 'a task keeps its drawer, author and date; its drawer changes only through kioku admin relocate');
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

CREATE TRIGGER task_keep_delete BEFORE DELETE ON task
BEGIN
    SELECT RAISE(ABORT, 'a task cannot be deleted; close it with `kioku close <task> --abandoned --reason <why>`');
END;

CREATE TRIGGER task_born_open BEFORE INSERT ON task
WHEN NEW.result IS NOT NULL
    OR NEW.proof IS NOT NULL
    OR NEW.close_reason IS NOT NULL
    OR NEW.step IS NOT NULL
    OR NEW.note_floor <> 0
    OR (NEW.for_owner = 0 AND (NEW.state <> 'open' OR NEW.holder IS NOT NULL))
    OR (NEW.for_owner = 1 AND (NEW.state <> 'parked' OR NEW.holder IS NOT (SELECT name FROM agent WHERE kind = 'owner')))
BEGIN
    SELECT RAISE(ABORT, CASE WHEN NEW.for_owner = 1
        THEN 'an owner task is born parked and held by the owner of the house'
        ELSE 'a task is born open, with nobody holding it' END);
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
    INSERT INTO event (agent, action, task, detail)
    VALUES (NEW.created_by, 'opened', NEW.id, CASE WHEN NEW.area = 1 THEN 'area' END);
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
    AND NOT (
        NEW.edit IS NOT OLD.edit
        AND NEW.edit = (SELECT max(id) FROM task_edit)
        AND OLD.area = 0
        AND NEW.area = 1
        AND EXISTS (SELECT 1 FROM task_edit AS e WHERE e.id = NEW.edit AND e.task = OLD.id AND e.area = 1)
        AND NEW.state = 'open'
        AND NEW.holder IS NULL
        AND NEW.parent IS NULL
        AND NEW.note_floor = (SELECT coalesce(max(id), 0) FROM task_note)
        AND NEW.result IS OLD.result
        AND NEW.close_reason IS OLD.close_reason
        AND NEW.proof IS OLD.proof
        AND NEW.step IS OLD.step
        AND NEW.handoff IS OLD.handoff
        AND NEW.move IS OLD.move
    )
BEGIN
    SELECT RAISE(
        ABORT,
        'a task changes state only through its steps or a handing over'
        || CASE WHEN NEW.holder IS NOT OLD.holder
            THEN '; to give the task to another agent use `kioku edit ' || OLD.id || ' --for <agent> --reason <why>`'
            ELSE '' END
        || CASE WHEN NEW.holder IS OLD.holder OR NEW.state IS NOT OLD.state
            THEN '; to change its state use `kioku take`, `kioku park`, `kioku close` or `kioku reopen`'
            ELSE '' END
    );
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
    AND NOT (
        NEW.edit IS NOT OLD.edit
        AND NEW.edit = (SELECT max(id) FROM task_edit)
        AND OLD.area = 0
        AND NEW.area = 1
        AND NEW.parent IS NULL
        AND EXISTS (SELECT 1 FROM task_edit AS e WHERE e.id = NEW.edit AND e.task = OLD.id AND e.area = 1)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task changes its parent only through kioku move');
END;

CREATE TRIGGER task_for_owner_by_handoff BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND NEW.for_owner IS NOT OLD.for_owner
    AND NOT (
        NEW.handoff IS NOT OLD.handoff
        AND NEW.handoff = (SELECT max(id) FROM task_handoff)
        AND EXISTS (
            SELECT 1 FROM task_handoff AS h JOIN agent AS a ON a.name = h.to_agent
            WHERE h.id = NEW.handoff AND h.task = OLD.id
                AND ((NEW.for_owner = 1 AND a.kind = 'owner') OR (NEW.for_owner = 0 AND OLD.for_owner = 1 AND a.kind <> 'owner'))
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'the owner mark of a task changes only when it is handed over: kioku edit <task> --for owner gives it, and --for <agent> takes it from the owner');
END;

CREATE TRIGGER task_area_born_at_the_first_level BEFORE INSERT ON task
WHEN NEW.area = 1 AND NEW.parent IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'an area lives at the first level: it hangs from no task; open it without --parent: `kioku open --area <title> --name <name> --why <why>`');
END;

CREATE TRIGGER task_area_born_with_a_name BEFORE INSERT ON task
WHEN NEW.area = 1 AND NEW.name IS NULL
BEGIN
    SELECT RAISE(ABORT, 'an area needs its short name; give it with --name <name>');
END;

CREATE TRIGGER task_area_born_not_an_idea BEFORE INSERT ON task
WHEN NEW.area = 1 AND NEW.idea <> 0
BEGIN
    SELECT RAISE(ABORT, 'an idea and the parent of the ideas are not areas; open the area as a task, not as an idea: `kioku open --area <title> --name <name> --why <why>`');
END;

CREATE TRIGGER task_area_born_not_a_step BEFORE INSERT ON task
WHEN NEW.area = 1 AND NEW.done_when IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'an area carries no done-when: a task with a done-when is a step, and a step is not an area; open the area without a done-when and open the steps under the tasks that hang from it');
END;

CREATE TRIGGER task_area_born_with_its_own_name BEFORE INSERT ON task
WHEN NEW.area = 1
    AND EXISTS (
        SELECT 1 FROM task AS other
        WHERE other.area = 1 AND other.state <> 'closed' AND other.drawer = NEW.drawer AND lower(other.name) = lower(NEW.name)
    )
BEGIN
    SELECT RAISE(ABORT, 'an area called that already lives in the drawer: ' || (
        SELECT other.id FROM task AS other
        WHERE other.area = 1 AND other.state <> 'closed' AND other.drawer = NEW.drawer AND lower(other.name) = lower(NEW.name)
        ORDER BY other.id LIMIT 1
    ) || '; choose another name');
END;

CREATE TRIGGER task_area_born_not_for_the_owner BEFORE INSERT ON task
WHEN NEW.area = 1 AND NEW.for_owner = 1
BEGIN
    SELECT RAISE(ABORT, 'an area is not an owner task: nobody holds it and nobody waits for the owner on it; open the area without --for owner, and open the question for the owner as a task under it: `kioku open --for owner --parent <area> --why <why> <title>`');
END;

CREATE TRIGGER task_area_keeps_the_first_level BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND NEW.area = 1
    AND NEW.parent IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'an area lives at the first level: it hangs from no task; put a task in its topic with `kioku move <task> --to <area>`');
END;

CREATE TRIGGER task_area_stays BEFORE UPDATE ON task
WHEN OLD.area = 1 AND NEW.area IS NOT 1
BEGIN
    SELECT RAISE(ABORT, 'an area does not stop being an area: the mark is never taken away; when its topic is over, close it with `kioku close <area> --abandoned --reason <why>` once nothing live hangs from it');
END;

CREATE TRIGGER task_area_by_edits BEFORE UPDATE ON task
WHEN OLD.uid LIKE '%-%'
    AND OLD.area = 0
    AND NEW.area = 1
    AND NOT (
        NEW.edit IS NOT OLD.edit
        AND NEW.edit = (SELECT max(id) FROM task_edit)
        AND EXISTS (SELECT 1 FROM task_edit AS e WHERE e.id = NEW.edit AND e.task = OLD.id AND e.area = 1)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task becomes an area only through kioku edit: `kioku edit <task> --area --name <name> --reason <why>`');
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

CREATE TRIGGER event_dated_by_database BEFORE INSERT ON event
WHEN NEW.action <> 'asked'
    AND NEW.at IS NOT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of an event is set by the database; leave the date out and the database writes it');
END;

-- The relocations. One row for each relocation of a tree of tasks (the task it starts from, the owner that does it and
-- the drawer it goes to), and the return of a relocation is another row that says which one it undoes. A row for each
-- task, memory and jot that changed drawer says where it was and where it went; the database applies it.
CREATE TABLE relocation (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    to_drawer TEXT NOT NULL REFERENCES drawer (id),
    undo_of INTEGER REFERENCES relocation (id),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT relocation_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

-- A relocation is undone once.
CREATE UNIQUE INDEX relocation_undone_once ON relocation (undo_of) WHERE undo_of IS NOT NULL;

CREATE TABLE relocation_row (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    relocation INTEGER NOT NULL REFERENCES relocation (id),
    kind TEXT NOT NULL CHECK (kind IN ('task', 'memory', 'jot')),
    item TEXT NOT NULL,
    from_drawer TEXT NOT NULL REFERENCES drawer (id),
    to_drawer TEXT NOT NULL REFERENCES drawer (id),
    CONSTRAINT relocation_row_changes_drawer CHECK (from_drawer <> to_drawer),
    UNIQUE (relocation, kind, item)
) STRICT;

CREATE INDEX relocation_row_item ON relocation_row (kind, item);

-- Who may relocate, and what: the owner, a task of work (not an idea and not the parent of the ideas), outside the
-- personal drawer on both sides, not an area, to a drawer other than the one it lives in. The return of a relocation is never
-- undone. SQLite runs first the trigger that was made last, so the owner is asked first.
CREATE TRIGGER relocation_undoes_a_relocation BEFORE INSERT ON relocation
WHEN NEW.undo_of IS NOT NULL AND (SELECT undo_of FROM relocation WHERE id = NEW.undo_of) IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a relocation that undoes another is not undone: undo');
END;

CREATE TRIGGER relocation_not_an_idea BEFORE INSERT ON relocation
WHEN (SELECT idea FROM task WHERE id = NEW.task) <> 0
BEGIN
    SELECT RAISE(ABORT, 'an idea and the parent of the ideas are not relocated');
END;

CREATE TRIGGER relocation_not_an_area BEFORE INSERT ON relocation
WHEN (SELECT area FROM task WHERE id = NEW.task) = 1
BEGIN
    SELECT RAISE(ABORT, 'an area is not relocated: it stays in its drawer');
END;

CREATE TRIGGER relocation_not_personal BEFORE INSERT ON relocation
WHEN (SELECT class FROM drawer WHERE id = NEW.to_drawer) = 'personal'
    OR (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
BEGIN
    SELECT RAISE(ABORT, 'the personal drawer is not mixed with the others: a personal task is not relocated and nothing is relocated to it');
END;

CREATE TRIGGER relocation_to_another_drawer BEFORE INSERT ON relocation
WHEN NEW.to_drawer IS (SELECT drawer FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'the task already lives in that drawer: relocate it to another one');
END;

CREATE TRIGGER relocation_by_the_owner BEFORE INSERT ON relocation
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'owner')
BEGIN
    SELECT RAISE(ABORT, 'only the owner relocates a tree of tasks: kioku admin relocate is for the owner');
END;

-- A relocation says so in the history of the task it starts from, from the drawer the task lives in before its rows
-- are applied, and says when that task hangs from an area, which stays in its drawer.
CREATE TRIGGER relocation_event AFTER INSERT ON relocation
BEGIN
    INSERT INTO event (agent, action, task, detail)
    SELECT NEW.agent, 'relocated', NEW.task,
        'from ' || t.drawer || ' to ' || NEW.to_drawer || ' | '
        || CASE WHEN NEW.undo_of IS NULL THEN 'relocation #' || NEW.id ELSE 'undo of #' || NEW.undo_of END
        || CASE WHEN (SELECT area FROM task WHERE id = t.parent) = 1 THEN ' | hangs from area ' || t.parent ELSE '' END
    FROM task AS t WHERE t.id = NEW.task;
END;

CREATE TRIGGER relocation_keep BEFORE UPDATE ON relocation
BEGIN
    SELECT RAISE(ABORT, 'a relocation cannot be changed');
END;

CREATE TRIGGER relocation_keep_delete BEFORE DELETE ON relocation
BEGIN
    SELECT RAISE(ABORT, 'a relocation cannot be deleted');
END;

-- A row is added to the newest relocation only, says where the thing is and the drawer the relocation goes to, and
-- is not an area and is not a task that an agent holds (an agent holds one active task in each drawer; a relocation
-- does not break it). The task that waits for the owner and that the owner holds parked is not held in that sense: the
-- owner is the one who relocates, so it goes with its tree and stays the owner's.
CREATE TRIGGER relocation_row_task_is_free BEFORE INSERT ON relocation_row
WHEN NEW.kind = 'task' AND (SELECT state FROM task WHERE id = NEW.item) IN ('active', 'parked')
    AND NOT (
        SELECT coalesce(for_owner = 1 AND state = 'parked' AND holder IN (SELECT name FROM agent WHERE kind = 'owner'), 0)
        FROM task WHERE id = NEW.item
    )
BEGIN
    SELECT RAISE(ABORT, 'a task that an agent holds is not relocated: held by ' || (SELECT holder FROM task WHERE id = NEW.item));
END;

CREATE TRIGGER relocation_row_not_an_area BEFORE INSERT ON relocation_row
WHEN NEW.kind = 'task' AND (SELECT area FROM task WHERE id = NEW.item) = 1
BEGIN
    SELECT RAISE(ABORT, 'an area is not relocated: it stays in its drawer');
END;

CREATE TRIGGER relocation_row_where_it_is BEFORE INSERT ON relocation_row
WHEN NEW.from_drawer IS NOT CASE NEW.kind
        WHEN 'task' THEN (SELECT drawer FROM task WHERE id = NEW.item)
        WHEN 'memory' THEN (SELECT drawer FROM memory WHERE id = CAST(NEW.item AS INTEGER))
        ELSE (SELECT drawer FROM jot WHERE id = CAST(NEW.item AS INTEGER))
    END
    OR NEW.to_drawer IS NOT (SELECT to_drawer FROM relocation WHERE id = NEW.relocation)
BEGIN
    SELECT RAISE(ABORT, 'a row of a relocation says where the thing is and goes to the drawer of the relocation');
END;

CREATE TRIGGER relocation_row_of_the_newest BEFORE INSERT ON relocation_row
WHEN NEW.relocation IS NOT (SELECT max(id) FROM relocation)
BEGIN
    SELECT RAISE(ABORT, 'a row is added only to the newest relocation');
END;

-- The row is applied: the task, the memory or the jot goes to its new drawer.
CREATE TRIGGER relocation_row_applies AFTER INSERT ON relocation_row
BEGIN
    UPDATE task SET drawer = NEW.to_drawer WHERE NEW.kind = 'task' AND id = NEW.item;
    UPDATE memory SET drawer = NEW.to_drawer WHERE NEW.kind = 'memory' AND id = CAST(NEW.item AS INTEGER);
    UPDATE jot SET drawer = NEW.to_drawer WHERE NEW.kind = 'jot' AND id = CAST(NEW.item AS INTEGER);
END;

CREATE TRIGGER relocation_row_keep BEFORE UPDATE ON relocation_row
BEGIN
    SELECT RAISE(ABORT, 'a row of a relocation cannot be changed');
END;

CREATE TRIGGER relocation_row_keep_delete BEFORE DELETE ON relocation_row
BEGIN
    SELECT RAISE(ABORT, 'a row of a relocation cannot be deleted');
END;

-- A memory and a jot change drawer only with the row of a relocation, like a task. The rule that keeps a memory whole
-- is made again with the exception, after the one about its task, where it was; its message keeps the way that it had
-- and names the relocation. The rules about a jot are made again in the order they had, so that they answer in the
-- same order: the one that keeps a jot whole was the first.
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
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be changed; replace it with `kioku supersede <number> --reason <why> <title> <body>`; its drawer changes only through kioku admin relocate');
END;

DROP TRIGGER jot_task_keep;
DROP TRIGGER jot_review_by;
DROP TRIGGER jot_review_to;
DROP TRIGGER jot_review_once;
DROP TRIGGER jot_keep;

CREATE TRIGGER jot_keep BEFORE UPDATE ON jot
WHEN NEW.id IS NOT OLD.id
    OR (
        NEW.drawer IS NOT OLD.drawer
        AND NOT EXISTS (
            SELECT 1 FROM relocation_row AS r
            WHERE r.id = (SELECT max(id) FROM relocation_row)
                AND r.kind = 'jot' AND r.item = CAST(OLD.id AS TEXT)
                AND r.from_drawer = OLD.drawer AND r.to_drawer = NEW.drawer
        )
    )
    OR NEW.author IS NOT OLD.author
    OR NEW.text IS NOT OLD.text
    OR NEW.job IS NOT OLD.job
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'a jot cannot be changed, only reviewed; its drawer changes only through kioku admin relocate');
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

CREATE TRIGGER jot_task_keep BEFORE UPDATE ON jot
WHEN NEW.task IS NOT OLD.task
BEGIN
    SELECT RAISE(ABORT, 'the task of a jot cannot change');
END;
