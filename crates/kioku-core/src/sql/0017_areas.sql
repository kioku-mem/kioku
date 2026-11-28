-- Schema version 17: areas. An area is a task with the area mark: a topic of a drawer at the first level, with its short
-- name, that nobody holds or takes, and from which the tasks and the memories of the topic hang. The mark is born with
-- the task or put by an edit with its reason, once, and is never taken away. A writer that skips the program is
-- refused like any other. An area is never a task of the owner, and an owner task is never made an area. Every refusal
-- of an area says what to do instead.

ALTER TABLE task ADD COLUMN area INTEGER NOT NULL DEFAULT 0 CHECK (area IN (0, 1));

-- An edit carries the mark the task has afterwards, like it carries the name.
ALTER TABLE task_edit ADD COLUMN area INTEGER NOT NULL DEFAULT 0 CHECK (area IN (0, 1));

-- The event of the birth of a task says when the task is an area.
DROP TRIGGER task_opened_event;

CREATE TRIGGER task_opened_event AFTER INSERT ON task
BEGIN
    INSERT INTO event (agent, action, task, detail)
    VALUES (NEW.created_by, 'opened', NEW.id, CASE WHEN NEW.area = 1 THEN 'area' END);
END;

-- The edit that makes an area writes the area and the parent it leaves, and writes the event of the parent that loses
-- a child. The task goes up to the first level, open, with nobody holding it, and with the floor of its notes at the
-- newest note, as when a task is reopened.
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
                ELSE '' END
            || CASE WHEN t.area IS NOT NEW.area THEN ' | area: no -> yes' ELSE '' END
            || CASE WHEN t.area IS NOT NEW.area AND t.parent IS NOT NULL THEN ' | parent: ' || t.parent || ' -> none' ELSE '' END,
            4
        ) || ' | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task;
    INSERT INTO event (agent, action, task, detail)
    SELECT NEW.agent, 'child_out', t.parent, NEW.task || ' to none | reason: ' || NEW.reason
    FROM task AS t WHERE t.id = NEW.task AND t.area = 0 AND NEW.area = 1 AND t.parent IS NOT NULL;
    UPDATE task
    SET title = NEW.title, why = NEW.why, description = NEW.description, name = NEW.name,
        done_when = NEW.done_when, decision = NEW.decision, area = NEW.area, edit = NEW.id,
        state = CASE WHEN area = 0 AND NEW.area = 1 THEN 'open' ELSE state END,
        holder = CASE WHEN area = 0 AND NEW.area = 1 THEN NULL ELSE holder END,
        parent = CASE WHEN area = 0 AND NEW.area = 1 THEN NULL ELSE parent END,
        note_floor = CASE WHEN area = 0 AND NEW.area = 1 THEN (SELECT coalesce(max(id), 0) FROM task_note) ELSE note_floor END
    WHERE id = NEW.task;
END;

-- The state of a task moves only with a step or a handing over, its parent also with a move, and now an edit that makes
-- the task an area moves both: the update carries the number of the newest edit, which is the task's own, makes it an
-- area, and leaves it open, with nobody holding it, with no parent and with the floor of its notes at the newest note.
-- The rules that guard an update of a task and were created after this one come back after it, in the same order, so
-- that an update that breaks several rules at once is still answered by the one created last: the mark of the idea, the
-- done-when, the pinned memory, the stuck mark, the parent and the owner mark.
DROP TRIGGER task_state_by_steps;
DROP TRIGGER task_idea_keep;
DROP TRIGGER task_done_when_by_edits;
DROP TRIGGER task_decision_by_edits;
DROP TRIGGER task_stuck_by_markings;
DROP TRIGGER task_parent_by_moves;
DROP TRIGGER task_for_owner_by_handoff;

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

-- An edit changes at least one of the fields, and now also the mark. The rule of the phrase of the owner was created
-- after it and comes back after it.
DROP TRIGGER task_edit_changes_something;
DROP TRIGGER task_edit_owner_needs_the_phrase;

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
        AND area IS NEW.area
)
BEGIN
    SELECT RAISE(ABORT, 'an edit changes at least one of the title, reason, description, name, done-when and pinned memory, or makes the task an area; change one of them with `kioku edit <task> --reason <why>` and the option of the field, or add --area to make the task an area');
END;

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

-- An area is born at the first level, with its short name, and is not an idea nor a step, and no other live area of
-- its drawer has the same name, whatever the capitals. Each rule holds in a case of its own, so that the message
-- always says the same cause.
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

-- An area is not a task of the owner: it is not born as one.
CREATE TRIGGER task_area_born_not_for_the_owner BEFORE INSERT ON task
WHEN NEW.area = 1 AND NEW.for_owner = 1
BEGIN
    SELECT RAISE(ABORT, 'an area is not an owner task: nobody holds it and nobody waits for the owner on it; open the area without --for owner, and open the question for the owner as a task under it: `kioku open --for owner --parent <area> --why <why> <title>`');
END;

-- The mark of an area is never taken away, and a task gets it only with an edit: the update must carry the number of
-- the newest edit, which is of this task and carries the mark. An area never hangs from a task.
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

-- An edit that carries the mark away from an area is refused by the rule of the update that applies it. An edit that
-- keeps an area carries its name, and the name is not the name of another live area of the drawer. An edit that makes
-- an area is made on a task that is not an idea, a debt or a step, that is in no order, and has its name; the reason,
-- the holder and the state are judged by the rules of every edit.
CREATE TRIGGER task_edit_area_has_a_name BEFORE INSERT ON task_edit
WHEN NEW.area = 1 AND NEW.name IS NULL
    AND trim(NEW.reason, ' ' || char(9, 10, 11, 12, 13)) <> ''
    AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'an area needs its short name; give it with --name <name>');
END;

CREATE TRIGGER task_edit_area_not_an_idea BEFORE INSERT ON task_edit
WHEN NEW.area = 1 AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 0 AND idea <> 0)
BEGIN
    SELECT RAISE(ABORT, 'an idea and the parent of the ideas are not made areas; open the area as a task and keep the idea as it is: `kioku open --area <title> --name <name> --why <why>`');
END;

CREATE TRIGGER task_edit_area_not_a_debt BEFORE INSERT ON task_edit
WHEN NEW.area = 1 AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 0 AND debt = 1)
BEGIN
    SELECT RAISE(ABORT, 'a debt is not made an area; open a new area for its topic: `kioku open --area <title> --name <name> --why <why>`');
END;

CREATE TRIGGER task_edit_area_not_a_step BEFORE INSERT ON task_edit
WHEN NEW.area = 1 AND NEW.done_when IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'an area carries no done-when: a task with a done-when is a step, and a step is not an area; edit the task without --area, or make an area of a task that has no done-when');
END;

CREATE TRIGGER task_edit_area_not_in_an_order BEFORE INSERT ON task_edit
WHEN NEW.area = 1
    AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 0)
    AND EXISTS (SELECT 1 FROM task_after WHERE task = NEW.task OR earlier = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'a task that goes after another or that another waits for is not made an area: take the order away first with kioku edit --drop-after');
END;

CREATE TRIGGER task_edit_area_with_its_own_name BEFORE INSERT ON task_edit
WHEN NEW.area = 1
    AND EXISTS (
        SELECT 1 FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND other.id <> me.id
            AND other.area = 1 AND other.state <> 'closed' AND lower(other.name) = lower(NEW.name)
    )
BEGIN
    SELECT RAISE(ABORT, 'an area called that already lives in the drawer: ' || (
        SELECT other.id FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND other.id <> me.id
            AND other.area = 1 AND other.state <> 'closed' AND lower(other.name) = lower(NEW.name)
        ORDER BY other.id LIMIT 1
    ) || '; choose another name with --name <name>');
END;

-- An edit never makes an area of a task that waits for the owner, whatever the phrase says.
CREATE TRIGGER task_edit_area_not_of_an_owner_task BEFORE INSERT ON task_edit
WHEN NEW.area = 1 AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 0 AND for_owner = 1)
BEGIN
    SELECT RAISE(ABORT, 'an owner task is not made an area: it waits for the owner; keep it as it is, and open the area with `kioku open --area <title> --name <name> --why <why>` and the question for the owner under it');
END;

-- Nobody takes an area and nobody hands it over, and an area is not closed over a task that waits for the owner. A
-- closed area is reopened only when no other live area of its drawer has its name.
CREATE TRIGGER task_step_area_not_taken BEFORE INSERT ON task_step
WHEN NEW.action = 'take' AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 1)
BEGIN
    SELECT RAISE(ABORT, 'an area is not taken: nobody holds it; take a task that hangs from it with `kioku take <task>`, or leave a note on the area with `kioku note <area> <text>`');
END;

CREATE TRIGGER task_step_area_reopens_with_its_own_name BEFORE INSERT ON task_step
WHEN NEW.action = 'reopen'
    AND EXISTS (
        SELECT 1 FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND me.area = 1 AND me.state = 'closed' AND other.id <> me.id
            AND other.area = 1 AND other.state <> 'closed' AND lower(other.name) = lower(me.name)
    )
BEGIN
    SELECT RAISE(ABORT, 'an area called that already lives in the drawer: ' || (
        SELECT other.id FROM task AS me JOIN task AS other ON other.drawer = me.drawer
        WHERE me.id = NEW.task AND me.area = 1 AND me.state = 'closed' AND other.id <> me.id
            AND other.area = 1 AND other.state <> 'closed' AND lower(other.name) = lower(me.name)
        ORDER BY other.id LIMIT 1
    ) || '; give the live area another name with `kioku edit <area> --name <name> --reason <why>`, or leave this one closed');
END;

CREATE TRIGGER task_handoff_area_not_taken BEFORE INSERT ON task_handoff
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 1)
BEGIN
    SELECT RAISE(ABORT, 'an area is not taken: nobody holds it; hand over a task that hangs from it with `kioku edit <task> --for <agent> --reason <why>`');
END;

CREATE TRIGGER task_move_area_stays_at_the_first_level BEFORE INSERT ON task_move
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 1)
BEGIN
    SELECT RAISE(ABORT, 'an area stays at the first level: it is not moved; move the tasks of its topic into it with `kioku move <task> --to <area>`');
END;

CREATE TRIGGER task_step_area_not_closed_over_owner_tasks BEFORE INSERT ON task_step
WHEN NEW.action = 'close'
    AND EXISTS (SELECT 1 FROM task WHERE id = NEW.task AND area = 1)
    AND EXISTS (
        WITH RECURSIVE below (id) AS (
            SELECT id FROM task WHERE parent = NEW.task AND state <> 'closed'
            UNION SELECT t.id FROM task AS t JOIN below AS b ON t.parent = b.id WHERE t.state <> 'closed'
        )
        SELECT 1 FROM below AS b JOIN task AS t ON t.id = b.id WHERE t.for_owner = 1
    )
BEGIN
    SELECT RAISE(ABORT, 'an area with a live task that waits for the owner is not closed: ' || (
        WITH RECURSIVE below (id) AS (
            SELECT id FROM task WHERE parent = NEW.task AND state <> 'closed'
            UNION SELECT t.id FROM task AS t JOIN below AS b ON t.parent = b.id WHERE t.state <> 'closed'
        )
        SELECT t.id FROM below AS b JOIN task AS t ON t.id = b.id WHERE t.for_owner = 1 ORDER BY t.id LIMIT 1
    ) || ' still waits; the owner closes it, or whoever has his phrase closes it with `kioku close <task> --ok <phrase>`, and then the area is closed');
END;

-- The rule about the form of a session was the newest rule of a step and answers first: it comes back after the rules of
-- the areas, as it was.
DROP TRIGGER task_step_session_has_a_form;

CREATE TRIGGER task_step_session_has_a_form BEFORE INSERT ON task_step
WHEN NEW.session IS NOT NULL
    AND (length(NEW.session) NOT BETWEEN 1 AND 128 OR NEW.session GLOB '*[^A-Za-z0-9_-]*')
BEGIN
    SELECT RAISE(ABORT, 'a session is 1 to 128 letters, digits, - and _');
END;

-- An area is not put in order.
CREATE TRIGGER task_after_area_is_not_put_in_order BEFORE INSERT ON task_after
WHEN EXISTS (SELECT 1 FROM task WHERE id IN (NEW.task, NEW.earlier) AND area = 1)
BEGIN
    SELECT RAISE(ABORT, 'an area is not put in order: it goes after no task and no task waits for it; put in order the tasks that hang from it with `kioku edit <task> --after <earlier> --reason <why>`');
END;
