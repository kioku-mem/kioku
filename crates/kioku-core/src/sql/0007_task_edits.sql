-- Schema version 7: editing a task and handing it over. A task gets an optional short name and an optional
-- description. Its title, reason, description and name change only by inserting a row of task_edit, which says why
-- and carries the whole text the task has afterwards; the database writes the event with the text from before and
-- applies the row. Who holds a task changes only by inserting a row of task_handoff, which parks the task, leaves a
-- parking note and writes its event. A writer that skips the program is refused like any other.

-- One edit: the title, reason, description and name the task has after it. The text from before is read from the
-- task when the row is applied, and kept whole in the event.
CREATE TABLE task_edit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    reason TEXT NOT NULL,
    title TEXT NOT NULL,
    why TEXT NOT NULL,
    description TEXT,
    name TEXT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_edit_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX task_edit_task ON task_edit (task);

-- One handing over: the agent that hands the task over and the agent that holds it afterwards.
CREATE TABLE task_handoff (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    to_agent TEXT NOT NULL REFERENCES agent (name),
    reason TEXT NOT NULL,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_handoff_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX task_handoff_task ON task_handoff (task);

-- The new columns of a task. edit and handoff name the newest edit and handing over that were applied to it.
ALTER TABLE task ADD COLUMN name TEXT
    CONSTRAINT task_name_is_given CHECK (name IS NULL OR trim(name, ' ' || char(9, 10, 11, 12, 13)) <> '')
    CONSTRAINT task_name_has_its_limit CHECK (name IS NULL OR length(name) <= 32);
ALTER TABLE task ADD COLUMN description TEXT
    CONSTRAINT task_description_is_given CHECK (description IS NULL OR trim(description, ' ' || char(9, 10, 11, 12, 13)) <> '')
    CONSTRAINT task_description_has_its_limit CHECK (description IS NULL OR length(description) <= 600);
ALTER TABLE task ADD COLUMN edit INTEGER REFERENCES task_edit (id);
ALTER TABLE task ADD COLUMN handoff INTEGER REFERENCES task_handoff (id);

-- A note that parks a task comes from a step that parks it or from a handing over.
ALTER TABLE task_note ADD COLUMN handoff INTEGER REFERENCES task_handoff (id);

-- The event table is rebuilt once more to admit the edited and handed events. The triggers that write to it go
-- first and come back after the rebuild, in the order that keeps the order in which they run.
DROP TRIGGER memory_saved_event;
DROP TRIGGER supersession_event;
DROP TRIGGER link_event;
DROP TRIGGER jot_event;
DROP TRIGGER jot_review_event;
DROP TRIGGER task_opened_event;
DROP TRIGGER task_step_moves_the_children;
DROP TRIGGER task_step_event;
DROP TRIGGER task_note_event;

CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (
        action IN (
            'saved', 'superseded', 'linked', 'jotted', 'reviewed',
            'opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed'
        )
    ),
    memory INTEGER REFERENCES memory (id),
    detail TEXT,
    task TEXT REFERENCES task (id),
    step INTEGER REFERENCES task_step (id),
    note INTEGER REFERENCES task_note (id),
    CONSTRAINT event_task_is_named CHECK (
        (action IN ('opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed'))
            = (task IS NOT NULL)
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

CREATE TRIGGER task_opened_event AFTER INSERT ON task
BEGIN
    INSERT INTO event (agent, action, task) VALUES (NEW.created_by, 'opened', NEW.id);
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

-- A parking note written by a handing over has its own event, so it leaves none here.
CREATE TRIGGER task_note_event AFTER INSERT ON task_note
WHEN NEW.handoff IS NULL
BEGIN
    INSERT INTO event (agent, action, task, step, note)
    VALUES (NEW.author, CASE NEW.parking WHEN 1 THEN 'parked' ELSE 'noted' END, NEW.task, NEW.step, NEW.id);
END;

-- The words of a task follow its title and its reason.
CREATE TRIGGER task_text_index AFTER UPDATE OF title, why ON task
BEGIN
    UPDATE task_fts SET title = NEW.title, why = NEW.why WHERE task = NEW.id;
END;

-- A parking note comes from the step that parks the task or from the handing over that parks it; a loose note has
-- neither.
DROP TRIGGER task_note_parking_needs_its_step;

CREATE TRIGGER task_note_parking_needs_its_step BEFORE INSERT ON task_note
WHEN (NEW.parking = 1 AND NEW.handoff IS NULL AND NOT EXISTS (
        SELECT 1 FROM task_step
        WHERE id = NEW.step AND action = 'park' AND task = NEW.task AND agent = NEW.author AND note = NEW.text
    ))
    OR (NEW.parking = 1 AND NEW.handoff IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM task_handoff
        WHERE id = NEW.handoff AND task = NEW.task AND agent = NEW.author
    ))
    OR (NEW.parking = 1 AND NEW.handoff IS NOT NULL AND NEW.step IS NOT NULL)
    OR (NEW.parking = 0 AND NEW.step IS NOT NULL)
    OR (NEW.parking = 0 AND NEW.handoff IS NOT NULL)
BEGIN
    SELECT RAISE(ABORT, 'a parking note comes only from parking the task or handing it over, and a loose note has neither');
END;

-- A task keeps its drawer, author and date. Its title, reason, description and name move only with an edit, and
-- its state and who holds it only with a step or a handing over.
DROP TRIGGER task_keep;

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

DROP TRIGGER task_state_by_steps;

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
BEGIN
    SELECT RAISE(ABORT, 'a task changes state only through its steps or a handing over');
END;

-- An edit is made by an agent that exists and is not a worker, on a task that exists and may be edited, with a
-- reason, and it changes something.
CREATE TRIGGER task_edit_known_task BEFORE INSERT ON task_edit
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_edit_known_agent BEFORE INSERT ON task_edit
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_edit_not_by_a_worker BEFORE INSERT ON task_edit
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot edit a task; it leaves a jot instead');
END;

CREATE TRIGGER task_edit_personal_needs_permission BEFORE INSERT ON task_edit
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

CREATE TRIGGER task_edit_not_closed BEFORE INSERT ON task_edit
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a closed task is not edited: kioku reopen');
END;

CREATE TRIGGER task_edit_held_by_other BEFORE INSERT ON task_edit
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

CREATE TRIGGER task_edit_needs_a_reason BEFORE INSERT ON task_edit
WHEN trim(NEW.reason, ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a reason is required to edit a task');
END;

CREATE TRIGGER task_edit_changes_something BEFORE INSERT ON task_edit
WHEN EXISTS (
    SELECT 1 FROM task
    WHERE id = NEW.task
        AND title IS NEW.title
        AND why IS NEW.why
        AND description IS NEW.description
        AND name IS NEW.name
)
BEGIN
    SELECT RAISE(ABORT, 'an edit changes at least one of the title, reason, description and name');
END;

-- An edit that passes writes its event, with the text from before and the text from after of each field that
-- changed, and is applied to the task.
CREATE TRIGGER task_edit_applies AFTER INSERT ON task_edit
BEGIN
    INSERT INTO event (agent, action, task, detail)
    SELECT NEW.agent, 'edited', NEW.task,
        substr(
            CASE WHEN t.title IS NOT NEW.title THEN ' | title: "' || t.title || '" -> "' || NEW.title || '"' ELSE '' END
            || CASE WHEN t.why IS NOT NEW.why THEN ' | why: "' || t.why || '" -> "' || NEW.why || '"' ELSE '' END
            || CASE WHEN t.description IS NOT NEW.description THEN ' | description: '
                || coalesce('"' || t.description || '"', 'none') || ' -> ' || coalesce('"' || NEW.description || '"', 'none')
                ELSE '' END
            || CASE WHEN t.name IS NOT NEW.name THEN ' | name: '
                || coalesce('"' || t.name || '"', 'none') || ' -> ' || coalesce('"' || NEW.name || '"', 'none')
                ELSE '' END,
            4
        ) || ' | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task;
    UPDATE task
    SET title = NEW.title, why = NEW.why, description = NEW.description, name = NEW.name, edit = NEW.id
    WHERE id = NEW.task;
END;

CREATE TRIGGER task_edit_keep BEFORE UPDATE ON task_edit
BEGIN
    SELECT RAISE(ABORT, 'a task edit cannot be changed');
END;

CREATE TRIGGER task_edit_keep_delete BEFORE DELETE ON task_edit
BEGIN
    SELECT RAISE(ABORT, 'a task edit cannot be deleted');
END;

-- A handing over is made by an agent that exists and is not a worker, on a task that exists and is not closed, to
-- an agent that exists, is not a worker, may write in the drawer of the task and does not hold the task already,
-- with a reason.
CREATE TRIGGER task_handoff_known_task BEFORE INSERT ON task_handoff
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_handoff_known_agent BEFORE INSERT ON task_handoff
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_handoff_not_by_a_worker BEFORE INSERT ON task_handoff
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot hand over a task; it leaves a jot instead');
END;

CREATE TRIGGER task_handoff_personal_needs_permission BEFORE INSERT ON task_handoff
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

CREATE TRIGGER task_handoff_not_closed BEFORE INSERT ON task_handoff
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a closed task is not handed over: kioku reopen');
END;

CREATE TRIGGER task_handoff_needs_a_reason BEFORE INSERT ON task_handoff
WHEN trim(NEW.reason, ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a reason is required to hand over a task');
END;

CREATE TRIGGER task_handoff_known_receiver BEFORE INSERT ON task_handoff
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.to_agent)
BEGIN
    SELECT RAISE(ABORT, 'the receiver is not an agent');
END;

CREATE TRIGGER task_handoff_receiver_not_a_worker BEFORE INSERT ON task_handoff
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.to_agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a task is not handed to a worker');
END;

CREATE TRIGGER task_handoff_receiver_personal BEFORE INSERT ON task_handoff
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.to_agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'the receiver may not write in the personal drawer');
END;

CREATE TRIGGER task_handoff_receiver_tied BEFORE INSERT ON task_handoff
WHEN EXISTS (SELECT 1 FROM agent_drawer WHERE agent = NEW.to_agent)
    AND NOT EXISTS (
        SELECT 1 FROM agent_drawer AS a JOIN task AS t ON t.drawer = a.drawer
        WHERE a.agent = NEW.to_agent AND t.id = NEW.task
    )
BEGIN
    SELECT RAISE(ABORT, 'the receiver is tied to other drawers');
END;

CREATE TRIGGER task_handoff_receiver_is_new BEFORE INSERT ON task_handoff
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND holder = NEW.to_agent)
BEGIN
    SELECT RAISE(ABORT, 'the receiver already holds the task');
END;

-- A handing over that passes writes its event, leaves the parking note that says from whom and why, and parks the
-- task for its new holder.
CREATE TRIGGER task_handoff_applies AFTER INSERT ON task_handoff
BEGIN
    INSERT INTO event (agent, action, task, detail)
    SELECT NEW.agent, 'handed', NEW.task,
        'from ' || coalesce(t.holder, 'nobody') || ' to ' || NEW.to_agent || ' | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task;
    INSERT INTO task_note (task, author, text, parking, handoff)
    SELECT NEW.task, NEW.agent,
        'handed from ' || coalesce(t.holder, 'nobody') || ' to ' || NEW.to_agent || ': ' || NEW.reason,
        1, NEW.id
    FROM task AS t WHERE t.id = NEW.task;
    UPDATE task SET state = 'parked', holder = NEW.to_agent, handoff = NEW.id WHERE id = NEW.task;
END;

CREATE TRIGGER task_handoff_keep BEFORE UPDATE ON task_handoff
BEGIN
    SELECT RAISE(ABORT, 'a handing over cannot be changed');
END;

CREATE TRIGGER task_handoff_keep_delete BEFORE DELETE ON task_handoff
BEGIN
    SELECT RAISE(ABORT, 'a handing over cannot be deleted');
END;
