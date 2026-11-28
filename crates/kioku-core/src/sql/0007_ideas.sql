-- Schema version 7: ideas. A task carries a mark: 0 for a task of work, 1 for an idea and 2 for the parent that
-- holds the ideas of a drawer. An idea is born like any task, open and held by nobody; the program then takes it and
-- parks it with the note idea in the same transaction, so the rules of the cycle stay as they are. The mark is
-- written once, at birth, and an idea is left out of the rule that an agent holds one active task in a drawer.

ALTER TABLE task ADD COLUMN idea INTEGER NOT NULL DEFAULT 0 CHECK (idea IN (0, 1, 2));

-- The mark of a task never changes.
CREATE TRIGGER task_idea_keep BEFORE UPDATE ON task
WHEN NEW.idea IS NOT OLD.idea
BEGIN
    SELECT RAISE(ABORT, 'the idea mark of a task cannot change');
END;

-- An agent holds one active task in each drawer; an idea is not counted, on either side: taking an idea parks
-- nothing, and an idea in progress does not stop the taking of a task.
DROP TRIGGER task_step_one_active;

CREATE TRIGGER task_step_one_active BEFORE INSERT ON task_step
WHEN NEW.action = 'take'
    AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent)
    AND EXISTS (
        SELECT 1 FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
            AND mine.idea <> 1 AND wanted.idea <> 1
    )
BEGIN
    SELECT RAISE(ABORT, 'the agent already holds an active task in this drawer: ' || (
        SELECT mine.id FROM task AS mine JOIN task AS wanted ON wanted.id = NEW.task
        WHERE mine.holder = NEW.agent AND mine.state = 'active' AND mine.drawer = wanted.drawer AND mine.id <> wanted.id
            AND mine.idea <> 1 AND wanted.idea <> 1
        ORDER BY mine.id LIMIT 1
    ));
END;

-- The same task is not alive twice, and a mark keeps its own company: an idea is the same only as another idea,
-- the parent of the ideas only as another such parent, and a task of work only as another task of work. A task
-- that is called like the parent of the ideas is a task, and an idea is not stopped by a task of the same words.
DROP TRIGGER task_not_a_twin;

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

-- The same rule when a closed task is reopened.
DROP TRIGGER task_step_reopen_no_twin;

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
