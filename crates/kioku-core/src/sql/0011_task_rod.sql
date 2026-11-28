-- Schema version 11: the done-when rod, the stuck mark and the memory a task comes from. A task gets three optional
-- columns. Its done-when changes only by an edit with its reason, like its title. Its pinned memory (decision) also
-- changes only by an edit, and only to a memory that counts today. Its stuck mark changes only by inserting a row of
-- task_stuck, which the database checks, writes an event for and applies. A writer that skips the program is refused
-- like any other.

ALTER TABLE task ADD COLUMN done_when TEXT
    CONSTRAINT task_done_when_is_given CHECK (done_when IS NULL OR trim(done_when, ' ' || char(9, 10, 11, 12, 13)) <> '')
    CONSTRAINT task_done_when_has_its_limit CHECK (done_when IS NULL OR length(done_when) <= 300);
ALTER TABLE task ADD COLUMN stuck TEXT
    CONSTRAINT task_stuck_is_given CHECK (stuck IS NULL OR trim(stuck, ' ' || char(9, 10, 11, 12, 13)) <> '')
    CONSTRAINT task_stuck_has_its_limit CHECK (stuck IS NULL OR length(stuck) <= 300);
ALTER TABLE task ADD COLUMN decision INTEGER REFERENCES memory (id);

CREATE INDEX task_decision ON task (decision) WHERE decision IS NOT NULL;

-- An edit carries the whole text the task has afterwards: now also its done-when and its pinned memory.
ALTER TABLE task_edit ADD COLUMN done_when TEXT;
ALTER TABLE task_edit ADD COLUMN decision INTEGER REFERENCES memory (id);

-- One marking: the agent that marks a task stuck with what it lacks, or that clears the mark (missing is null).
CREATE TABLE task_stuck (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    missing TEXT
        CONSTRAINT task_stuck_missing_is_given CHECK (missing IS NULL OR trim(missing, ' ' || char(9, 10, 11, 12, 13)) <> '')
        CONSTRAINT task_stuck_missing_has_its_limit CHECK (missing IS NULL OR length(missing) <= 300),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_stuck_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX task_stuck_task ON task_stuck (task);

-- The event table is rebuilt once more to admit the stuck and unstuck events, and keeps the pinned and asked events.
-- The triggers that write to it go first and come back after the rebuild, in the order in which they were created
-- before, so that the order in which they run does not change. The one that carries the pin to the memory that
-- replaces another goes with them: it was created after the one that writes the supersession event, and must stay
-- after it.
DROP TRIGGER memory_saved_event;
DROP TRIGGER supersession_event;
DROP TRIGGER link_event;
DROP TRIGGER jot_event;
DROP TRIGGER jot_review_event;
DROP TRIGGER task_opened_event;
DROP TRIGGER task_step_moves_the_children;
DROP TRIGGER task_step_event;
DROP TRIGGER task_note_event;
DROP TRIGGER task_edit_applies;
DROP TRIGGER task_handoff_applies;
DROP TRIGGER pin_event;
DROP TRIGGER supersession_carries_the_pin;

CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (
        action IN (
            'saved', 'superseded', 'linked', 'jotted', 'reviewed',
            'opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed',
            'pinned', 'asked', 'stuck', 'unstuck'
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
            'stuck', 'unstuck'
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

-- An edit that passes writes its event, with the text from before and the text from after of each field that
-- changed, and is applied to the task. The done-when and the pinned memory come after the name.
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
                ELSE '' END
            || CASE WHEN t.done_when IS NOT NEW.done_when THEN ' | done-when: '
                || coalesce('"' || t.done_when || '"', 'none') || ' -> ' || coalesce('"' || NEW.done_when || '"', 'none')
                ELSE '' END
            || CASE WHEN t.decision IS NOT NEW.decision THEN ' | decision: '
                || coalesce('#' || t.decision, 'none') || ' -> ' || coalesce('#' || NEW.decision, 'none')
                ELSE '' END,
            4
        ) || ' | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task;
    UPDATE task
    SET title = NEW.title, why = NEW.why, description = NEW.description, name = NEW.name,
        done_when = NEW.done_when, decision = NEW.decision, edit = NEW.id
    WHERE id = NEW.task;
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

CREATE TRIGGER pin_event AFTER INSERT ON pin
BEGIN
    INSERT INTO event (agent, action, memory, detail) VALUES (NEW.agent, 'pinned', NEW.memory, NEW.paper);
END;

-- The memory that replaces others lives in the paper of the first one that had a pin, in the order the replacements
-- are written; the memory that already has a pin keeps it. The pin is made in the name of the owner of the new
-- memory.
CREATE TRIGGER supersession_carries_the_pin AFTER INSERT ON supersession
WHEN NOT EXISTS (SELECT 1 FROM pin WHERE memory = NEW.new)
BEGIN
    INSERT INTO pin (memory, paper, agent)
    SELECT NEW.new, p.paper, m.owner
    FROM pin AS p, memory AS m
    WHERE p.memory = NEW.old AND m.id = NEW.new
    ORDER BY p.id DESC
    LIMIT 1;
END;

-- A question about a quiet task is written only by kioku idle: with its text, dated by the database, and never in
-- the name of a worker. In the personal drawer it is written only by who may write there.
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

-- The done-when of a task changes only with an edit: the update must carry the number of the newest edit, which
-- must be of this task and carry this done-when.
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

-- The pinned memory of a task changes only with an edit, in the same way.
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

-- A task is pinned to a memory that counts today: it exists and is current. When it was replaced, the message says
-- which memory counts today.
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

CREATE TRIGGER task_edit_decision_is_current BEFORE INSERT ON task_edit
WHEN NEW.decision IS NOT NULL
    AND NEW.decision IS NOT (SELECT decision FROM task WHERE id = NEW.task)
    AND NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.decision AND state = 'current')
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

-- The done-when of a task is changed, not taken away.
CREATE TRIGGER task_edit_keeps_the_rod BEFORE INSERT ON task_edit
WHEN NEW.done_when IS NULL AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND done_when IS NOT NULL)
BEGIN
    SELECT RAISE(ABORT, 'the done-when of a task is changed, not taken away');
END;

-- An edit changes at least one of the title, reason, description, name, done-when and pinned memory.
DROP TRIGGER task_edit_changes_something;

CREATE TRIGGER task_edit_changes_something BEFORE INSERT ON task_edit
WHEN EXISTS (
    SELECT 1 FROM task
    WHERE id = NEW.task
        AND title IS NEW.title
        AND why IS NEW.why
        AND description IS NEW.description
        AND name IS NEW.name
        AND done_when IS NEW.done_when
        AND decision IS NEW.decision
)
BEGIN
    SELECT RAISE(ABORT, 'an edit changes at least one of the title, reason, description, name, done-when and pinned memory');
END;

-- A task is born without a stuck mark. The mark is put and taken away by a row of task_stuck, made by an agent that
-- exists and is not a worker, on a task that exists, is not closed and is not held by another agent, and that
-- changes the mark.
CREATE TRIGGER task_born_unstuck BEFORE INSERT ON task
WHEN NEW.stuck IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a task is born without a stuck mark; mark it with kioku stuck');
END;

CREATE TRIGGER task_stuck_known_task BEFORE INSERT ON task_stuck
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_stuck_known_agent BEFORE INSERT ON task_stuck
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_stuck_not_by_a_worker BEFORE INSERT ON task_stuck
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot mark a task stuck; it leaves a jot instead');
END;

CREATE TRIGGER task_stuck_personal_needs_permission BEFORE INSERT ON task_stuck
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

CREATE TRIGGER task_stuck_not_closed BEFORE INSERT ON task_stuck
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a closed task is not marked stuck: kioku reopen');
END;

CREATE TRIGGER task_stuck_held_by_other BEFORE INSERT ON task_stuck
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

CREATE TRIGGER task_stuck_changes_something BEFORE INSERT ON task_stuck
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND stuck IS NEW.missing)
BEGIN
    SELECT RAISE(ABORT, CASE WHEN NEW.missing IS NULL THEN 'the task is not stuck' ELSE 'the task is already stuck with that' END);
END;

-- A marking that passes writes its event and is applied to the task.
CREATE TRIGGER task_stuck_applies AFTER INSERT ON task_stuck
BEGIN
    INSERT INTO event (agent, action, task, detail)
    VALUES (
        NEW.agent,
        CASE WHEN NEW.missing IS NULL THEN 'unstuck' ELSE 'stuck' END,
        NEW.task,
        CASE WHEN NEW.missing IS NULL THEN NULL ELSE 'missing: ' || NEW.missing END
    );
    UPDATE task SET stuck = NEW.missing WHERE id = NEW.task;
END;

CREATE TRIGGER task_stuck_keep BEFORE UPDATE ON task_stuck
BEGIN
    SELECT RAISE(ABORT, 'a task marking cannot be changed');
END;

CREATE TRIGGER task_stuck_keep_delete BEFORE DELETE ON task_stuck
BEGIN
    SELECT RAISE(ABORT, 'a task marking cannot be deleted');
END;

-- The mark of a task changes only with a marking: the update must carry what the newest marking of this task says.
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
