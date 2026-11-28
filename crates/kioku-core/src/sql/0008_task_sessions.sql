-- Schema version 8: the session of a take. A step that takes a task can say which session of the agent took it, and
-- the rule of one active task for each agent and drawer is measured by session as well: the same agent keeps one in
-- each session, and a step with no session counts as one more session. The database does not know whether a session
-- is alive; the program decides that.

ALTER TABLE task_step ADD COLUMN session TEXT;

-- The two rules of taking are made again with the session in them. They are dropped here and created below, and the
-- rule about the form of a session goes last, so that it answers first: SQLite runs the trigger created last first.
DROP TRIGGER task_step_already_active;
DROP TRIGGER task_step_one_active;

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

-- One active task for each agent, drawer and session.
CREATE TRIGGER task_step_one_active BEFORE INSERT ON task_step
WHEN NEW.action = 'take'
    AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (
        SELECT 1 FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
            AND (SELECT s.session FROM task_step AS s WHERE s.id = mine.step) IS NEW.session
    )
BEGIN
    SELECT RAISE(ABORT, 'the agent already holds an active task in this drawer: ' || (
        SELECT mine.id FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
            AND (SELECT s.session FROM task_step AS s WHERE s.id = mine.step) IS NEW.session
        ORDER BY mine.id LIMIT 1
    ));
END;

-- A session is 1 to 128 letters, digits, '-' and '_'.
CREATE TRIGGER task_step_session_has_a_form BEFORE INSERT ON task_step
WHEN NEW.session IS NOT NULL
    AND (length(NEW.session) NOT BETWEEN 1 AND 128 OR NEW.session GLOB '*[^A-Za-z0-9_-]*')
BEGIN
    SELECT RAISE(ABORT, 'a session is 1 to 128 letters, digits, - and _');
END;
