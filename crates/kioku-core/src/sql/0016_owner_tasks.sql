-- Schema version 16: tasks that wait for the owner of the house, and disputes. A task of the owner is born parked, held
-- by the owner and marked, and it moves only with the phrase of the owner: the phrase is a decision of the task that
-- whoever acts writes together with the change, and the database refuses the change without it, also for a writer that
-- skips the program. A dispute links two current memories to one task of the owner. No event is new.

-- The mark of a task of the owner. It changes only when the task is handed over to the owner or taken from the owner.
ALTER TABLE task ADD COLUMN for_owner INTEGER NOT NULL DEFAULT 0 CHECK (for_owner IN (0, 1));

-- The phrase of the owner as the database knows it: the decision of the task that an agent saved to move it, which
-- must be the newest memory of the house. The program writes it in the same transaction as the change it allows and
-- closes it when the command ends: a closed phrase allows nothing, so one phrase never serves a second command.
CREATE TABLE owner_phrase (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    memory INTEGER NOT NULL UNIQUE REFERENCES memory (id),
    closed INTEGER NOT NULL DEFAULT 0 CHECK (closed IN (0, 1)),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT owner_phrase_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE INDEX owner_phrase_task ON owner_phrase (task);

-- One dispute: the task of the owner and the two memories that clash, in the order they were given.
CREATE TABLE dispute (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    task TEXT NOT NULL REFERENCES task (id),
    memory_a INTEGER NOT NULL REFERENCES memory (id),
    memory_b INTEGER NOT NULL REFERENCES memory (id),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        CONSTRAINT dispute_date_has_a_form CHECK (
            at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'
        )
) STRICT;

CREATE UNIQUE INDEX dispute_one_for_each_task ON dispute (task);
CREATE INDEX dispute_memory_a ON dispute (memory_a);
CREATE INDEX dispute_memory_b ON dispute (memory_b);

-- The rules that already exist and now have an exception for a task of the owner are made again below, each group
-- after the drop of all its members and in the order in which they were created, because SQLite runs first the rule
-- created last and the order decides which message a refused write gets.

-- The rules of a task that is born. The one that says how it is born gives the task of the owner its own birth.
DROP TRIGGER task_born_unstuck;
DROP TRIGGER task_born_with_a_current_decision;
DROP TRIGGER task_not_a_twin;
DROP TRIGGER task_parent_same_drawer;
DROP TRIGGER task_known_parent;
DROP TRIGGER task_debt_has_a_parent;
DROP TRIGGER task_uid_is_assigned;
DROP TRIGGER task_born_open;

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

-- A parking note comes from a step or a handing over; the first note of a task of the owner is the exception.
DROP TRIGGER task_note_parking_needs_its_step;

CREATE TRIGGER task_note_parking_needs_its_step BEFORE INSERT ON task_note
WHEN (NEW.parking = 1 AND NEW.handoff IS NULL AND NOT EXISTS (
        SELECT 1 FROM task_step
        WHERE id = NEW.step AND action = 'park' AND task = NEW.task AND agent = NEW.author AND note = NEW.text
    )
        AND NOT (
            NEW.step IS NULL
            AND NOT EXISTS (SELECT 1 FROM task_note WHERE task = NEW.task)
            AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND for_owner = 1 AND created_by = NEW.author)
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

-- The rules of a step. Closing a task of the owner is not held back by who holds it, and reopening reads who closed it.
DROP TRIGGER task_step_session_has_a_form;
DROP TRIGGER task_step_reopen_no_twin;
DROP TRIGGER task_step_one_active;
DROP TRIGGER task_step_reopen_needs_a_reason;
DROP TRIGGER task_step_reopen_by_the_closer;
DROP TRIGGER task_step_reopen_needs_closed;
DROP TRIGGER task_step_children_to_a_place;
DROP TRIGGER task_step_children_to_only_abandoned;
DROP TRIGGER task_step_done_needs_closed_children;
DROP TRIGGER task_step_close_needs_a_proof;
DROP TRIGGER task_step_close_needs_a_reason;
DROP TRIGGER task_step_close_needs_a_result;
DROP TRIGGER task_step_park_needs_a_note;
DROP TRIGGER task_step_park_needs_active;
DROP TRIGGER task_step_already_active;
DROP TRIGGER task_step_held_by_other;

CREATE TRIGGER task_step_held_by_other BEFORE INSERT ON task_step
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent AND NOT (for_owner = 1 AND NEW.action = 'close'))
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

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

CREATE TRIGGER task_step_park_needs_active BEFORE INSERT ON task_step
WHEN NEW.action = 'park'
    AND EXISTS (
        SELECT 1 FROM task
        WHERE id = NEW.task AND (state = 'open' OR (state = 'parked' AND holder = NEW.agent))
    )
BEGIN
    SELECT RAISE(ABORT, 'only an active task can be parked; take it first with `kioku take ' || NEW.task || '`');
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
    AND EXISTS (SELECT 1 FROM task AS t WHERE t.id = NEW.task AND t.state = 'closed' AND (CASE WHEN t.for_owner = 1 THEN (SELECT s.agent FROM task_step AS s WHERE s.task = t.id AND s.action = 'close' ORDER BY s.id DESC LIMIT 1) ELSE t.holder END) <> NEW.agent)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a task is reopened by the agent who closed it: ' || (
        SELECT (CASE WHEN t.for_owner = 1 THEN (SELECT s.agent FROM task_step AS s WHERE s.task = t.id AND s.action = 'close' ORDER BY s.id DESC LIMIT 1) ELSE t.holder END) FROM task AS t WHERE t.id = NEW.task
    ));
END;

CREATE TRIGGER task_step_reopen_needs_a_reason BEFORE INSERT ON task_step
WHEN NEW.action = 'reopen'
    AND EXISTS (SELECT 1 FROM task AS t WHERE t.id = NEW.task AND t.state = 'closed' AND (CASE WHEN t.for_owner = 1 THEN (SELECT s.agent FROM task_step AS s WHERE s.task = t.id AND s.action = 'close' ORDER BY s.id DESC LIMIT 1) ELSE t.holder END) = NEW.agent)
    AND trim(coalesce(NEW.reason, ''), ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a reason is required to reopen a task');
END;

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
        WHERE me.id = NEW.task AND me.state = 'closed' AND (CASE WHEN me.for_owner = 1 THEN (SELECT s.agent FROM task_step AS s WHERE s.task = me.id AND s.action = 'close' ORDER BY s.id DESC LIMIT 1) ELSE me.holder END) = NEW.agent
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

-- What a step does to the task. A task of the owner keeps its holder when it closes and is parked when it reopens.
DROP TRIGGER task_step_event;
DROP TRIGGER task_step_moves_the_children;
DROP TRIGGER task_step_applies_reopen;
DROP TRIGGER task_step_applies_close;

CREATE TRIGGER task_step_applies_close AFTER INSERT ON task_step
WHEN NEW.action = 'close'
BEGIN
    UPDATE task
    SET state = 'closed', result = NEW.result, holder = CASE WHEN for_owner = 1 THEN holder ELSE NEW.agent END,
        close_reason = NEW.reason, proof = NEW.proof, step = NEW.id
    WHERE id = NEW.task;
END;

CREATE TRIGGER task_step_applies_reopen AFTER INSERT ON task_step
WHEN NEW.action = 'reopen'
BEGIN
    UPDATE task
    SET state = CASE WHEN for_owner = 1 THEN 'parked' ELSE 'open' END,
        holder = CASE WHEN for_owner = 1 THEN holder ELSE NULL END,
        result = NULL, proof = NULL, close_reason = NULL,
        note_floor = (SELECT coalesce(max(id), 0) FROM task_note), step = NEW.id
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

-- The note event goes again, with no change, so that the rules that write events keep their order.
DROP TRIGGER task_note_event;

CREATE TRIGGER task_note_event AFTER INSERT ON task_note
WHEN NEW.handoff IS NULL
BEGIN
    INSERT INTO event (agent, action, task, step, note)
    VALUES (NEW.author, CASE NEW.parking WHEN 1 THEN 'parked' ELSE 'noted' END, NEW.task, NEW.step, NEW.id);
END;

-- The edit rule that writes its event goes again, with no change, for the same reason.
DROP TRIGGER task_edit_applies;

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

-- The rules of an edit. A task of the owner is judged by the rule of its phrase, not by who holds it.
DROP TRIGGER task_edit_changes_something;
DROP TRIGGER task_edit_keeps_the_rod;
DROP TRIGGER task_edit_decision_is_current;
DROP TRIGGER task_edit_needs_a_reason;
DROP TRIGGER task_edit_held_by_other;

CREATE TRIGGER task_edit_held_by_other BEFORE INSERT ON task_edit
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent AND for_owner = 0)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

CREATE TRIGGER task_edit_needs_a_reason BEFORE INSERT ON task_edit
WHEN trim(NEW.reason, ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'a reason is required to edit a task');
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

CREATE TRIGGER task_edit_keeps_the_rod BEFORE INSERT ON task_edit
WHEN NEW.done_when IS NULL AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND done_when IS NOT NULL)
BEGIN
    SELECT RAISE(ABORT, 'the done-when of a task is changed, not taken away');
END;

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

-- What a handing over does to the task, now also the owner mark.
DROP TRIGGER task_handoff_applies;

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
    UPDATE task
    SET state = 'parked', holder = NEW.to_agent, handoff = NEW.id,
        for_owner = EXISTS (SELECT 1 FROM agent WHERE name = NEW.to_agent AND kind = 'owner')
    WHERE id = NEW.task;
END;

-- The rules of a move.
DROP TRIGGER task_move_work_only;
DROP TRIGGER task_move_no_twin;
DROP TRIGGER task_move_personal_needs_permission;
DROP TRIGGER task_move_personal_not_mixed;
DROP TRIGGER task_move_held_by_other;

CREATE TRIGGER task_move_held_by_other BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent AND for_owner = 0)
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

CREATE TRIGGER task_move_work_only BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id IN (NEW.task, NEW.to_parent) AND idea <> 0)
BEGIN
    SELECT RAISE(ABORT, 'an idea and the parent of the ideas are not moved, and no task of work hangs from them');
END;

-- The rules of an order.
DROP TRIGGER task_after_work_only;
DROP TRIGGER task_after_personal_needs_permission;
DROP TRIGGER task_after_personal_not_mixed;
DROP TRIGGER task_after_held_by_other;

CREATE TRIGGER task_after_held_by_other BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent AND for_owner = 0)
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

CREATE TRIGGER task_after_work_only BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task WHERE id IN (NEW.task, NEW.earlier) AND idea <> 0)
BEGIN
    SELECT RAISE(ABORT, 'an idea and the parent of the ideas are not put in order, and no task waits for them');
END;

-- The rules of taking an order away.
DROP TRIGGER task_after_drop_held_by_other;

CREATE TRIGGER task_after_drop_held_by_other BEFORE INSERT ON task_after_drop
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent AND for_owner = 0)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

-- The rules of a stuck mark.
DROP TRIGGER task_stuck_changes_something;
DROP TRIGGER task_stuck_held_by_other;

CREATE TRIGGER task_stuck_held_by_other BEFORE INSERT ON task_stuck
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND state IN ('active', 'parked') AND holder <> NEW.agent AND for_owner = 0)
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
BEGIN
    SELECT RAISE(ABORT, 'the task is held by ' || (SELECT holder FROM task WHERE id = NEW.task) || '; leave a note instead');
END;

CREATE TRIGGER task_stuck_changes_something BEFORE INSERT ON task_stuck
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND stuck IS NEW.missing)
BEGIN
    SELECT RAISE(ABORT, CASE WHEN NEW.missing IS NULL THEN 'the task is not stuck' ELSE 'the task is already stuck with that' END);
END;

-- The owner mark changes only with a handing over that gives the task to the owner or takes it from the owner.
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

-- The phrase: a decision of the task written by the one who gives it, and the newest memory of the house.
CREATE TRIGGER owner_phrase_is_a_decision BEFORE INSERT ON owner_phrase
WHEN NOT EXISTS (
    SELECT 1 FROM memory WHERE id = NEW.memory AND kind = 'decision' AND task = NEW.task AND owner = NEW.agent
)
BEGIN
    SELECT RAISE(ABORT, 'a phrase is a decision of the task, written by the agent that gives it');
END;

CREATE TRIGGER owner_phrase_is_the_newest BEFORE INSERT ON owner_phrase
WHEN NEW.memory IS NOT (SELECT max(id) FROM memory)
BEGIN
    SELECT RAISE(ABORT, 'a phrase is the newest memory of the house');
END;

CREATE TRIGGER owner_phrase_keep BEFORE UPDATE ON owner_phrase
WHEN NOT (
    OLD.closed = 0 AND NEW.closed = 1 AND NEW.id = OLD.id AND NEW.task = OLD.task AND NEW.agent = OLD.agent
    AND NEW.memory = OLD.memory AND NEW.at = OLD.at
)
BEGIN
    SELECT RAISE(ABORT, 'a phrase is only closed, once, and nothing else of it changes');
END;

CREATE TRIGGER owner_phrase_keep_delete BEFORE DELETE ON owner_phrase
BEGIN
    SELECT RAISE(ABORT, 'a phrase cannot be deleted');
END;

-- Closing a task of the owner: the proof is a decision of the task saved by whoever closes it, which is what
-- kioku close --ok writes. The owner abandons without one.
CREATE TRIGGER task_step_owner_close_needs_the_phrase BEFORE INSERT ON task_step
WHEN NEW.action = 'close'
    AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND for_owner = 1 AND state <> 'closed')
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind <> 'worker')
    AND NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'owner' AND NEW.result = 'abandoned')
    AND (
        NEW.proof IS NULL
        OR NOT (
            NEW.proof GLOB 'memory #[0-9]*' AND length(NEW.proof) BETWEEN 9 AND 26 AND substr(NEW.proof, 9) NOT GLOB '*[^0-9]*'
            AND EXISTS (
                SELECT 1 FROM memory
                WHERE id = CAST(substr(NEW.proof, 9) AS INTEGER) AND kind = 'decision' AND task = NEW.task AND owner = NEW.agent
            )
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner is closed with the phrase of whoever closes it: kioku close <task> --ok <phrase>; the owner abandons it without one');
END;

-- Changing a task of the owner, except its short name, needs the phrase.
CREATE TRIGGER task_edit_owner_needs_the_phrase BEFORE INSERT ON task_edit
WHEN EXISTS (
        SELECT 1 FROM task
        WHERE id = NEW.task AND for_owner = 1 AND state <> 'closed'
            AND (title IS NOT NEW.title OR why IS NOT NEW.why OR description IS NOT NEW.description
                OR done_when IS NOT NEW.done_when OR decision IS NOT NEW.decision)
    )
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND NOT EXISTS (
        SELECT 1 FROM owner_phrase AS p
        WHERE p.task = NEW.task AND p.agent = NEW.agent
            AND p.closed = 0 AND p.id = (SELECT max(id) FROM owner_phrase)
            AND p.memory = (SELECT max(id) FROM memory)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner changes its title, reason, description, done-when or memory only with the phrase of the owner: kioku edit <task> ... --ok <phrase>');
END;

-- Giving a task to the owner or taking it from the owner needs the phrase, and a task goes to the owner only while
-- nobody holds it.
CREATE TRIGGER task_handoff_owner_needs_the_phrase BEFORE INSERT ON task_handoff
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND EXISTS (
        SELECT 1 FROM task AS t
        WHERE t.id = NEW.task AND t.state <> 'closed'
            AND (
                (t.for_owner = 0 AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.to_agent AND kind = 'owner'))
                OR (t.for_owner = 1 AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.to_agent AND kind <> 'owner'))
            )
    )
    AND NOT EXISTS (
        SELECT 1 FROM owner_phrase AS p
        WHERE p.task = NEW.task AND p.agent = NEW.agent
            AND p.closed = 0 AND p.id = (SELECT max(id) FROM owner_phrase)
            AND p.memory = (SELECT max(id) FROM memory)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task is given to the owner or taken from the owner only with the phrase of the owner: kioku edit <task> --for owner --ok <phrase>, or --for <agent> --ok <phrase>');
END;

CREATE TRIGGER task_handoff_to_the_owner_when_nobody_holds_it BEFORE INSERT ON task_handoff
WHEN EXISTS (
    SELECT 1 FROM task AS t JOIN agent AS a ON a.name = NEW.to_agent AND a.kind = 'owner'
    WHERE t.id = NEW.task AND t.for_owner = 0 AND t.state IN ('active', 'parked') AND t.holder IS NOT NEW.to_agent
)
BEGIN
    SELECT RAISE(ABORT, 'a task goes to the owner only while nobody holds it: open a child task for the owner with kioku open --parent <task> --for owner');
END;

-- Moving a task of the owner, putting it in order and taking its order away need the phrase.
CREATE TRIGGER task_move_owner_needs_the_phrase BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND for_owner = 1 AND state <> 'closed')
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND NOT EXISTS (
        SELECT 1 FROM owner_phrase AS p
        WHERE p.task = NEW.task AND p.agent = NEW.agent
            AND p.closed = 0 AND p.id = (SELECT max(id) FROM owner_phrase)
            AND p.memory = (SELECT max(id) FROM memory)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner moves only with the phrase of the owner: kioku move <task> --to <parent> --reason <why> --ok <phrase>');
END;

CREATE TRIGGER task_after_owner_needs_the_phrase BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND for_owner = 1 AND state <> 'closed')
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND NOT EXISTS (
        SELECT 1 FROM owner_phrase AS p
        WHERE p.task = NEW.task AND p.agent = NEW.agent
            AND p.closed = 0 AND p.id = (SELECT max(id) FROM owner_phrase)
            AND p.memory = (SELECT max(id) FROM memory)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner is put in order only with the phrase of the owner: kioku edit <task> --after <task> --reason <why> --ok <phrase>');
END;

CREATE TRIGGER task_after_drop_owner_needs_the_phrase BEFORE INSERT ON task_after_drop
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND for_owner = 1 AND state <> 'closed')
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND NOT EXISTS (
        SELECT 1 FROM owner_phrase AS p
        WHERE p.task = NEW.task AND p.agent = NEW.agent
            AND p.closed = 0 AND p.id = (SELECT max(id) FROM owner_phrase)
            AND p.memory = (SELECT max(id) FROM memory)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner loses its order only with the phrase of the owner: kioku edit <task> --drop-after <task> --reason <why> --ok <phrase>');
END;

CREATE TRIGGER task_stuck_owner_needs_the_phrase BEFORE INSERT ON task_stuck
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND for_owner = 1 AND state <> 'closed')
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND NOT EXISTS (
        SELECT 1 FROM owner_phrase AS p
        WHERE p.task = NEW.task AND p.agent = NEW.agent
            AND p.closed = 0 AND p.id = (SELECT max(id) FROM owner_phrase)
            AND p.memory = (SELECT max(id) FROM memory)
    )
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner is marked stuck or cleared only with the phrase of the owner: kioku stuck <task> --missing <text> --ok <phrase>, or --clear --ok <phrase>');
END;

-- A dispute links two current memories to one task of the owner, once for the task and once for the pair, in any
-- order.
CREATE TRIGGER dispute_of_an_owner_task BEFORE INSERT ON dispute
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND for_owner = 1)
BEGIN
    SELECT RAISE(ABORT, 'a dispute hangs from an owner task, and this task is not one');
END;

CREATE TRIGGER dispute_between_current_memories BEFORE INSERT ON dispute
WHEN NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.memory_a AND state = 'current')
    OR NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.memory_b AND state = 'current')
BEGIN
    SELECT RAISE(ABORT, 'a dispute is between two memories that are current, and memory #' || CASE
        WHEN NOT EXISTS (SELECT 1 FROM memory WHERE id = NEW.memory_a AND state = 'current') THEN NEW.memory_a
        ELSE NEW.memory_b END || ' is not');
END;

CREATE TRIGGER dispute_not_itself BEFORE INSERT ON dispute
WHEN NEW.memory_a = NEW.memory_b
BEGIN
    SELECT RAISE(ABORT, 'a memory is not disputed against itself');
END;

CREATE TRIGGER dispute_once BEFORE INSERT ON dispute
WHEN EXISTS (
    SELECT 1 FROM dispute
    WHERE task = NEW.task
        OR (memory_a = NEW.memory_a AND memory_b = NEW.memory_b)
        OR (memory_a = NEW.memory_b AND memory_b = NEW.memory_a)
)
BEGIN
    SELECT RAISE(ABORT, 'this dispute is already open or answered in ' || (
        SELECT task FROM dispute
        WHERE task = NEW.task
            OR (memory_a = NEW.memory_a AND memory_b = NEW.memory_b)
            OR (memory_a = NEW.memory_b AND memory_b = NEW.memory_a)
        ORDER BY id LIMIT 1
    ));
END;

CREATE TRIGGER dispute_keep BEFORE UPDATE ON dispute
BEGIN
    SELECT RAISE(ABORT, 'a dispute cannot be changed');
END;

CREATE TRIGGER dispute_keep_delete BEFORE DELETE ON dispute
BEGIN
    SELECT RAISE(ABORT, 'a dispute cannot be deleted');
END;

-- Closing a task and passing its children on moves every live child with it, and that is a move of a child that waits
-- for the owner, which needs his phrase: an agent does not pass such a child on, and the owner does.
CREATE TRIGGER task_step_owner_children_are_not_passed_on BEFORE INSERT ON task_step
WHEN NEW.action = 'close' AND NEW.children_to IS NOT NULL
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND EXISTS (SELECT 1 FROM task WHERE parent = NEW.task AND for_owner = 1 AND state <> 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner is not passed on with children_to: ' || (
        SELECT id FROM task WHERE parent = NEW.task AND for_owner = 1 AND state <> 'closed' ORDER BY id LIMIT 1
    ) || ' needs the phrase of the owner to move: kioku move <task> --to <task> --reason <why> --ok <phrase> first, or the owner closes the mother');
END;

-- The rule about the form of a session is the newest of the rules of a step, as the migration of the sessions
-- made it, so it still answers first: it goes after the rules above that guard a step.
CREATE TRIGGER task_step_session_has_a_form BEFORE INSERT ON task_step
WHEN NEW.session IS NOT NULL
    AND (length(NEW.session) NOT BETWEEN 1 AND 128 OR NEW.session GLOB '*[^A-Za-z0-9_-]*')
BEGIN
    SELECT RAISE(ABORT, 'a session is 1 to 128 letters, digits, - and _');
END;
