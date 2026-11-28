-- Schema version 13: the session of a take. A step that takes a task can say which session of the agent took it, and
-- the rule of one active task for each agent and drawer is measured by session as well: the same agent keeps one in
-- each session, and a step with no session counts as one more session. The database does not know whether a session
-- is alive; the program decides that. No table is rebuilt: only a column is added.

ALTER TABLE task_step ADD COLUMN session TEXT;

-- The two rules of taking are made again with the session in them (task_step_already_active and task_step_one_active;
-- the second one keeps the conditions of ideas that migration 9 gave it). SQLite runs first the trigger created last,
-- so that the rules of a step keep answering in the order they had, every rule of the same moment that was created
-- after task_step_already_active is made again here, as it was and in the order it had, and the rule about the form
-- of a session goes last, so that it answers first.

DROP TRIGGER task_step_already_active;
DROP TRIGGER task_step_park_needs_active;
DROP TRIGGER task_step_park_needs_a_note;
DROP TRIGGER task_step_close_needs_a_result;
DROP TRIGGER task_step_close_needs_a_reason;
DROP TRIGGER task_step_close_needs_a_proof;
DROP TRIGGER task_step_done_needs_closed_children;
DROP TRIGGER task_step_children_to_only_abandoned;
DROP TRIGGER task_step_children_to_a_place;
DROP TRIGGER task_step_reopen_needs_closed;
DROP TRIGGER task_step_reopen_by_the_closer;
DROP TRIGGER task_step_reopen_needs_a_reason;
DROP TRIGGER task_step_one_active;
DROP TRIGGER task_step_reopen_no_twin;

-- Taking a task that the agent holds active is refused, unless it is taken from another session: that passes the
-- task to the new session, and it leaves the same event as any take.
CREATE TRIGGER task_step_already_active BEFORE INSERT ON task_step
WHEN NEW.action = 'take'
    AND EXISTS (
        SELECT 1 FROM task
        WHERE id = NEW.task AND state = 'active' AND holder = NEW.agent
            AND (SELECT s.session FROM task_step AS s WHERE s.id = task.step) IS NEW.session
    )
BEGIN
    SELECT RAISE(ABORT, 'the task is already active');
END;

-- From here to the form of the session: the same rules, as they were, made again to keep their order.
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

-- One active task for each agent, drawer and session (ideas stay out of it, as before).
CREATE TRIGGER task_step_one_active BEFORE INSERT ON task_step
WHEN NEW.action = 'take'
    AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (
        SELECT 1 FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
            AND mine.idea <> 1 AND wanted.idea <> 1
            AND (SELECT s.session FROM task_step AS s WHERE s.id = mine.step) IS NEW.session
    )
BEGIN
    SELECT RAISE(ABORT, 'the agent already holds an active task in this drawer: ' || (
        SELECT mine.id FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
            AND mine.idea <> 1 AND wanted.idea <> 1
            AND (SELECT s.session FROM task_step AS s WHERE s.id = mine.step) IS NEW.session
        ORDER BY mine.id LIMIT 1
    ));
END;

CREATE TRIGGER task_step_reopen_no_twin BEFORE INSERT ON task_step
WHEN NEW.action = 'reopen'
    AND trim(coalesce(NEW.reason, ''), ' ' || char(9, 10, 11, 12, 13)) <> ''
    AND EXISTS (
        SELECT 1 FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND me.state = 'closed' AND me.holder = NEW.agent
            AND other.state <> 'closed'
            AND other.id <> me.id
            AND other.idea = me.idea
            AND other.title_key = me.title_key
            AND (other.parent IS me.parent OR other.parent IS NULL OR me.parent IS NULL)
            AND other.id IS NOT me.parent
    )
BEGIN
    SELECT RAISE(ABORT, 'the same task is already alive: ' || (
        SELECT other.id FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND other.state <> 'closed'
            AND other.id <> me.id
            AND other.idea = me.idea
            AND other.title_key = me.title_key
            AND (other.parent IS me.parent OR other.parent IS NULL OR me.parent IS NULL)
            AND other.id IS NOT me.parent
        ORDER BY other.id LIMIT 1
    ));
END;

-- A session is 1 to 128 letters, digits, '-' and '_'.
CREATE TRIGGER task_step_session_has_a_form BEFORE INSERT ON task_step
WHEN NEW.session IS NOT NULL
    AND (length(NEW.session) NOT BETWEEN 1 AND 128 OR NEW.session GLOB '*[^A-Za-z0-9_-]*')
BEGIN
    SELECT RAISE(ABORT, 'a session is 1 to 128 letters, digits, - and _');
END;
