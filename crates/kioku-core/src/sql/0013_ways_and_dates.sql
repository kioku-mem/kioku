-- Schema version 13: the refusals of the database that wrote by hand say what to do instead, and an event or a memory
-- written by hand carries the date of the database or is refused. Tables and columns do not change.
--
-- A trigger that is dropped and created again runs before the ones that were created before it, and the database
-- answers with the message of the one that runs first. So every trigger that was created after one that changes
-- is dropped and created again right after it, in the order it had, with its own text, and the order in which the
-- rules answer is the same as before.

-- The state of a task moves only with a step or a handing over, and now the answer says which way to go. The five
-- rules on a task that were created after it come back after it.
DROP TRIGGER task_idea_keep;
DROP TRIGGER task_done_when_by_edits;
DROP TRIGGER task_decision_by_edits;
DROP TRIGGER task_stuck_by_markings;
DROP TRIGGER task_parent_by_moves;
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
BEGIN
    SELECT RAISE(ABORT, 'a task changes its parent only through kioku move');
END;

-- Parking: the message names the way to take the task first. The rule that asks for a note was created after it and
-- comes back after it.
DROP TRIGGER task_step_park_needs_a_note;
DROP TRIGGER task_step_park_needs_active;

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

-- Replacing: the message names the memory that already replaced the old one and the command that replaces it. The
-- three rules on a replacement that were created after it come back after it.
DROP TRIGGER supersession_no_cycle;
DROP TRIGGER supersession_dated_by_database;
DROP TRIGGER supersession_not_by_a_worker;
DROP TRIGGER supersession_only_current;

CREATE TRIGGER supersession_only_current BEFORE INSERT ON supersession
WHEN (SELECT state FROM memory WHERE id = NEW.old) <> 'current'
BEGIN
    SELECT RAISE(
        ABORT,
        'only a current memory can be superseded' || coalesce(
            (
                SELECT '; memory #' || NEW.old || ' was superseded by #' || s.new
                    || ', so replace that one with `kioku supersede ' || s.new || ' --reason <why> <title> <body>`'
                FROM supersession AS s WHERE s.old = NEW.old
            ),
            ''
        )
    );
END;

CREATE TRIGGER supersession_no_cycle BEFORE INSERT ON supersession
WHEN EXISTS (
    WITH RECURSIVE ahead (id) AS (
        SELECT s.new FROM supersession AS s WHERE s.old = NEW.new
        UNION
        SELECT s.new FROM supersession AS s JOIN ahead AS a ON s.old = a.id
    )
    SELECT 1 FROM ahead WHERE id = NEW.old
)
BEGIN
    SELECT RAISE(ABORT, 'a supersession cannot make a cycle');
END;

CREATE TRIGGER supersession_dated_by_database BEFORE INSERT ON supersession
WHEN NEW.at <> strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a supersession is set by the database');
END;

CREATE TRIGGER supersession_not_by_a_worker BEFORE INSERT ON supersession
WHEN EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'worker')
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot replace a memory; it leaves a jot instead');
END;

-- A memory and a task that are changed or deleted by hand are told the command that does what they wanted: a memory is
-- replaced, and a task is closed. Each is the only rule of its kind that runs on its table and event, so no other
-- rule is created again behind it.
DROP TRIGGER memory_keep;
DROP TRIGGER memory_keep_delete;
DROP TRIGGER task_keep_delete;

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
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be changed; replace it with `kioku supersede <number> --reason <why> <title> <body>`');
END;

CREATE TRIGGER memory_keep_delete BEFORE DELETE ON memory
BEGIN
    SELECT RAISE(ABORT, 'a memory cannot be deleted; replace it with `kioku supersede <number> --reason <why> <title> <body>`');
END;

CREATE TRIGGER task_keep_delete BEFORE DELETE ON task
BEGIN
    SELECT RAISE(ABORT, 'a task cannot be deleted; close it with `kioku close <task> --abandoned --reason <why>`');
END;

-- An event and a memory carry the date of the database: a row written by hand with another date is refused. The
-- program never writes a date, so what it writes is not touched. The question of a quiet task has its own rule for
-- its date and is left to it. Whoever rebuilds the table of events or of memories creates these two rules again after
-- copying the rows, because dropping the old table drops them with it, and one that needs old dates drops them
-- before it writes.
CREATE TRIGGER event_dated_by_database BEFORE INSERT ON event
WHEN NEW.action <> 'asked'
    AND NEW.at IS NOT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of an event is set by the database; leave the date out and the database writes it');
END;

CREATE TRIGGER memory_dated_by_database BEFORE INSERT ON memory
WHEN NEW.created_at IS NOT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
BEGIN
    SELECT RAISE(ABORT, 'the date of a memory is set by the database; leave created_at out and the database writes it');
END;
