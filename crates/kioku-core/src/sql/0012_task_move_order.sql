-- Schema version 12: moving a task under another parent and putting tasks in order. The parent of a task changes only
-- by inserting a row of task_move, which says why; the database writes the three events and applies the row. A writer
-- that skips the program is refused like any other.

-- One move: the task, the agent that moves it, the parent it hangs from afterwards and why. The parent from before is
-- read from the task when the row is applied, and kept in the events.
CREATE TABLE task_move (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    to_parent TEXT NOT NULL REFERENCES task (id),
    reason TEXT NOT NULL,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_move_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX task_move_task ON task_move (task);

-- The newest move that was applied to a task, the key that lets its parent change.
ALTER TABLE task ADD COLUMN move INTEGER REFERENCES task_move (id);

-- The event table is rebuilt once more to admit the events of a move and of an order, and keeps every action that
-- the earlier migrations admit: the pinned and asked events and the stuck and unstuck events. The triggers that write
-- to it go first and come back after the rebuild, in the order in which they were created before, so that the order
-- in which they run does not change. The one that carries the pin to the memory that replaces another goes with them:
-- it was created after the one that writes the supersession event, and must stay after it. So does the one that
-- applies a stuck mark, which writes an event.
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
DROP TRIGGER task_stuck_applies;

CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (
        action IN (
            'saved', 'superseded', 'linked', 'jotted', 'reviewed',
            'opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed',
            'pinned', 'asked', 'stuck', 'unstuck',
            'child_out', 'child_in', 'after_added', 'after_dropped'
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
            'stuck', 'unstuck', 'child_out', 'child_in', 'after_added', 'after_dropped'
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

-- The state of a task moves only with a step or a handing over, and its parent also with a move: the update that
-- carries the number of the newest move, which is the task's own and leads to the parent it asks for, passes, and
-- changes nothing else.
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

-- The rules that guard an update of a task and were created after the rule of the state come back after it, in the same
-- order, so that an update that breaks several rules at once is still answered by the one created last.
DROP TRIGGER task_idea_keep;
DROP TRIGGER task_done_when_by_edits;
DROP TRIGGER task_decision_by_edits;
DROP TRIGGER task_stuck_by_markings;

-- The mark of a task never changes.
CREATE TRIGGER task_idea_keep BEFORE UPDATE ON task
WHEN NEW.idea IS NOT OLD.idea
BEGIN
    SELECT RAISE(ABORT, 'the idea mark of a task cannot change');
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

-- The parent of a task is written by a move and by closing its parent with the children going elsewhere, and by
-- nothing else. This rule is created after the one above so that it answers first, and says the way.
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

-- A move is made by an agent that exists and is not a worker, of a task that exists, to a parent that exists, with a
-- reason. Each rule below holds in a case of its own, so that the message always says the same cause.
CREATE TRIGGER task_move_known_task BEFORE INSERT ON task_move
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_move_known_parent BEFORE INSERT ON task_move
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.to_parent)
BEGIN
    SELECT RAISE(ABORT, 'unknown parent task');
END;

CREATE TRIGGER task_move_known_agent BEFORE INSERT ON task_move
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_move_not_by_a_worker BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot move a task; it leaves a jot instead');
END;

CREATE TRIGGER task_move_needs_a_reason BEFORE INSERT ON task_move
WHEN trim(NEW.reason, ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a reason is required to move a task');
END;

CREATE TRIGGER task_move_not_itself BEFORE INSERT ON task_move
WHEN NEW.task = NEW.to_parent
BEGIN
    SELECT RAISE(ABORT, 'a task cannot hang from itself');
END;

CREATE TRIGGER task_move_changes_the_parent BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND parent IS NEW.to_parent)
BEGIN
    SELECT RAISE(ABORT, 'the task already hangs from that parent');
END;

CREATE TRIGGER task_move_no_cycle BEFORE INSERT ON task_move
WHEN NEW.task <> NEW.to_parent
    AND EXISTS (
        WITH RECURSIVE inside (id) AS (
            SELECT t.id FROM task AS t WHERE t.parent = NEW.task
            UNION
            SELECT t.id FROM task AS t JOIN inside AS i ON t.parent = i.id
        )
        SELECT 1 FROM inside WHERE inside.id = NEW.to_parent
    )
BEGIN
    SELECT RAISE(ABORT, 'the parent hangs from the task, so the move would make a cycle');
END;

CREATE TRIGGER task_move_not_closed BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a closed task is not moved: kioku reopen');
END;

CREATE TRIGGER task_move_parent_not_closed BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.to_parent AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'the parent is closed, and nothing hangs from a closed task');
END;

CREATE TRIGGER task_move_held_by_other BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

CREATE TRIGGER task_move_personal_not_mixed BEFORE INSERT ON task_move
WHEN EXISTS (
    SELECT 1
    FROM task AS t JOIN drawer AS d ON d.id = t.drawer
        JOIN task AS p JOIN drawer AS pd ON pd.id = p.drawer
    WHERE t.id = NEW.task AND p.id = NEW.to_parent AND (d.class = 'personal') <> (pd.class = 'personal')
)
BEGIN
    SELECT RAISE(ABORT, 'personal tasks are not mixed with the others: a personal task hangs only from a personal task');
END;

CREATE TRIGGER task_move_personal_needs_permission BEFORE INSERT ON task_move
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.to_parent) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

-- The same task is not alive twice under a parent: the same title without capitals or extra spaces.
CREATE TRIGGER task_move_no_twin BEFORE INSERT ON task_move
WHEN EXISTS (
    SELECT 1 FROM task AS me JOIN task AS other ON other.title_key = me.title_key
    WHERE me.id = NEW.task
        AND me.state <> 'closed'
        AND other.id <> me.id
        AND other.id <> NEW.to_parent
        AND other.state <> 'closed'
        AND other.parent = NEW.to_parent
)
BEGIN
    SELECT RAISE(ABORT, 'the same task is already alive: ' || (
        SELECT other.id FROM task AS me JOIN task AS other ON other.title_key = me.title_key
        WHERE me.id = NEW.task
            AND other.id <> me.id
            AND other.id <> NEW.to_parent
            AND other.state <> 'closed'
            AND other.parent = NEW.to_parent
        ORDER BY other.id LIMIT 1
    ));
END;

-- An idea and the parent of the ideas are not moved, and no task of work hangs from them: they hang together, in the
-- drawer where they were written.
CREATE TRIGGER task_move_work_only BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id IN (NEW.task, NEW.to_parent) AND idea <> 0)
BEGIN
    SELECT RAISE(ABORT, 'an idea and the parent of the ideas are not moved, and no task of work hangs from them');
END;

-- A move that passes writes its three events, one in the task and one in each parent, and is applied to the task.
CREATE TRIGGER task_move_applies AFTER INSERT ON task_move
BEGIN
    INSERT INTO event (agent, action, task, detail)
    SELECT NEW.agent, 'moved', NEW.task,
        'from ' || coalesce(t.parent, 'none') || ' to ' || NEW.to_parent || ' | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task;
    INSERT INTO event (agent, action, task, detail)
    SELECT NEW.agent, 'child_out', t.parent, NEW.task || ' to ' || NEW.to_parent || ' | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task AND t.parent IS NOT NULL;
    INSERT INTO event (agent, action, task, detail)
    SELECT NEW.agent, 'child_in', NEW.to_parent,
        NEW.task || ' from ' || coalesce(t.parent, 'none') || ' | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task;
    UPDATE task SET parent = NEW.to_parent, move = NEW.id WHERE id = NEW.task;
END;

CREATE TRIGGER task_move_keep BEFORE UPDATE ON task_move
BEGIN
    SELECT RAISE(ABORT, 'a task move cannot be changed');
END;

CREATE TRIGGER task_move_keep_delete BEFORE DELETE ON task_move
BEGIN
    SELECT RAISE(ABORT, 'a task move cannot be deleted');
END;

-- One order: a task goes after another one, as the agent says. The reason is there when the order is put by an edit
-- and is empty when the task was opened with it. An order is said once.
CREATE TABLE task_after (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    earlier TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    reason TEXT
        CONSTRAINT task_after_reason_is_given CHECK (reason IS NULL OR trim(reason, ' ' || char(9, 10, 11, 12, 13)) <> ''),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_after_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        ),
    CONSTRAINT task_after_is_said_once UNIQUE (task, earlier)
) STRICT;

CREATE INDEX task_after_earlier ON task_after (earlier);

-- One order taken away: the task, the earlier task it stops going after, who does it and why. The row stays; the order
-- it takes away leaves the table of orders.
CREATE TABLE task_after_drop (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    earlier TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    reason TEXT NOT NULL,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT task_after_drop_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX task_after_drop_task ON task_after_drop (task);

-- An order is put by an agent that exists and is not a worker, between two tasks that exist, on a task that may be put
-- in order. Each rule holds in a case of its own, so that the message always says the same cause.
CREATE TRIGGER task_after_known_task BEFORE INSERT ON task_after
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_after_known_earlier BEFORE INSERT ON task_after
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.earlier)
BEGIN
    SELECT RAISE(ABORT, 'unknown earlier task');
END;

CREATE TRIGGER task_after_known_agent BEFORE INSERT ON task_after
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_after_not_by_a_worker BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot put tasks in order; it leaves a jot instead');
END;

CREATE TRIGGER task_after_not_itself BEFORE INSERT ON task_after
WHEN NEW.task = NEW.earlier
BEGIN
    SELECT RAISE(ABORT, 'a task cannot go after itself');
END;

CREATE TRIGGER task_after_not_twice BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task_after WHERE task = NEW.task AND earlier = NEW.earlier)
BEGIN
    SELECT RAISE(ABORT, 'the task already goes after that one: an order is said once');
END;

CREATE TRIGGER task_after_no_cycle BEFORE INSERT ON task_after
WHEN NEW.task <> NEW.earlier
    AND EXISTS (
        WITH RECURSIVE before_it (id) AS (
            SELECT NEW.earlier
            UNION
            SELECT a.earlier FROM task_after AS a JOIN before_it AS b ON a.task = b.id
        )
        SELECT 1 FROM before_it WHERE before_it.id = NEW.task
    )
BEGIN
    SELECT RAISE(ABORT, 'the order would make a cycle: the earlier task already goes after the task');
END;

CREATE TRIGGER task_after_not_closed BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a closed task is not put in order: kioku reopen');
END;

CREATE TRIGGER task_after_held_by_other BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

CREATE TRIGGER task_after_personal_not_mixed BEFORE INSERT ON task_after
WHEN EXISTS (
    SELECT 1
    FROM task AS t JOIN drawer AS d ON d.id = t.drawer
        JOIN task AS e JOIN drawer AS ed ON ed.id = e.drawer
    WHERE t.id = NEW.task AND e.id = NEW.earlier AND (d.class = 'personal') <> (ed.class = 'personal')
)
BEGIN
    SELECT RAISE(ABORT, 'personal tasks are not put in order with the others: a personal task goes only after a personal task');
END;

CREATE TRIGGER task_after_personal_needs_permission BEFORE INSERT ON task_after
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.earlier) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

-- An idea and the parent of the ideas are not put in order, and no task waits for them.
CREATE TRIGGER task_after_work_only BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task WHERE id IN (NEW.task, NEW.earlier) AND idea <> 0)
BEGIN
    SELECT RAISE(ABORT, 'an idea and the parent of the ideas are not put in order, and no task waits for them');
END;

CREATE TRIGGER task_after_applies AFTER INSERT ON task_after
BEGIN
    INSERT INTO event (agent, action, task, detail)
    VALUES (NEW.agent, 'after_added', NEW.task, 'after ' || NEW.earlier || coalesce(' | reason: ' || NEW.reason, ''));
END;

CREATE TRIGGER task_after_keep BEFORE UPDATE ON task_after
BEGIN
    SELECT RAISE(ABORT, 'an order cannot be changed');
END;

-- An order leaves the table only when the row that takes it away has just been applied: the newest event is the one
-- that says so for this task and this earlier task.
CREATE TRIGGER task_after_keep_delete BEFORE DELETE ON task_after
WHEN NOT EXISTS (
    SELECT 1 FROM event AS e
    WHERE e.id = (SELECT max(id) FROM event)
        AND e.action = 'after_dropped'
        AND e.task = OLD.task
        AND substr(e.detail, 1, length('after ' || OLD.earlier || ' | ')) = 'after ' || OLD.earlier || ' | '
)
BEGIN
    SELECT RAISE(ABORT, 'an order is taken away only with kioku edit --drop-after, and it says why');
END;

-- Taking an order away is made by an agent that exists and is not a worker, on a task that exists and may be put in
-- order, with a reason, and the order has to be there.
CREATE TRIGGER task_after_drop_known_task BEFORE INSERT ON task_after_drop
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER task_after_drop_known_agent BEFORE INSERT ON task_after_drop
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent)
BEGIN
    SELECT RAISE(ABORT, 'unknown agent');
END;

CREATE TRIGGER task_after_drop_not_by_a_worker BEFORE INSERT ON task_after_drop
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot put tasks in order; it leaves a jot instead');
END;

CREATE TRIGGER task_after_drop_needs_a_reason BEFORE INSERT ON task_after_drop
WHEN trim(NEW.reason, ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a reason is required to take an order away');
END;

CREATE TRIGGER task_after_drop_is_there BEFORE INSERT ON task_after_drop
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
    AND NOT EXISTS (SELECT 1 FROM task_after WHERE task = NEW.task AND earlier = NEW.earlier)
BEGIN
    SELECT RAISE(ABORT, 'the task does not go after that one');
END;

CREATE TRIGGER task_after_drop_personal_needs_permission BEFORE INSERT ON task_after_drop
WHEN (SELECT d.class FROM task AS t JOIN drawer AS d ON d.id = t.drawer WHERE t.id = NEW.task) = 'personal'
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker' AND personal = 0)
BEGIN
    SELECT RAISE(ABORT, 'only the owner and the agents the owner allowed write in the personal drawer');
END;

CREATE TRIGGER task_after_drop_not_closed BEFORE INSERT ON task_after_drop
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a closed task is not put in order: kioku reopen');
END;

CREATE TRIGGER task_after_drop_held_by_other BEFORE INSERT ON task_after_drop
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

CREATE TRIGGER task_after_drop_applies AFTER INSERT ON task_after_drop
BEGIN
    INSERT INTO event (agent, action, task, detail)
    VALUES (NEW.agent, 'after_dropped', NEW.task, 'after ' || NEW.earlier || ' | reason: ' || NEW.reason);
    DELETE FROM task_after WHERE task = NEW.task AND earlier = NEW.earlier;
END;

CREATE TRIGGER task_after_drop_keep BEFORE UPDATE ON task_after_drop
BEGIN
    SELECT RAISE(ABORT, 'a dropped order cannot be changed');
END;

CREATE TRIGGER task_after_drop_keep_delete BEFORE DELETE ON task_after_drop
BEGIN
    SELECT RAISE(ABORT, 'a dropped order cannot be deleted');
END;
