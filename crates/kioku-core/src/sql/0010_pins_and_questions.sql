-- Schema version 10: pinning a memory to the paper where its rule lives, and asking about quiet tasks. A pin is one
-- row of pin: which memory, which paper and who pinned it; the database checks it, writes its event and keeps it for
-- good, so a memory that is pinned twice has two rows and the newest one is where it lives. When a memory is
-- replaced the pin passes to the memory that replaces it, in the same transaction as the replacement. A question
-- about a quiet task is an event of its own, and the database accepts it only with the text of the program, with its
-- own date and not from a worker. A writer that skips the program is refused like any other.

CREATE TABLE pin (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    memory INTEGER NOT NULL REFERENCES memory (id),
    paper TEXT NOT NULL,
    agent TEXT NOT NULL REFERENCES agent (name)
) STRICT;

CREATE INDEX pin_memory ON pin (memory, id);

-- The event table is rebuilt once more to admit the pinned and asked events. The triggers that write to it go first
-- and come back after the rebuild, in the order in which they were created before, so that the order in which they
-- run does not change.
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

CREATE TABLE event_next (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    agent TEXT NOT NULL REFERENCES agent (name),
    action TEXT NOT NULL CHECK (
        action IN (
            'saved', 'superseded', 'linked', 'jotted', 'reviewed',
            'opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed',
            'pinned', 'asked'
        )
    ),
    memory INTEGER REFERENCES memory (id),
    detail TEXT,
    task TEXT REFERENCES task (id),
    step INTEGER REFERENCES task_step (id),
    note INTEGER REFERENCES task_note (id),
    CONSTRAINT event_task_is_named CHECK (
        (action IN ('opened', 'taken', 'parked', 'noted', 'closed', 'reopened', 'moved', 'edited', 'handed', 'asked'))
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

-- A pin is made by the owner of a memory that is current. A worker owns no memory, so it pins none.
CREATE TRIGGER pin_of_its_owner BEFORE INSERT ON pin
WHEN NOT EXISTS (
    SELECT 1 FROM memory
    WHERE id = NEW.memory
        AND owner = NEW.agent
        AND state = 'current'
)
BEGIN
    SELECT RAISE(ABORT, 'only the owner of a current memory pins it: kioku pin');
END;

-- The paper is one line of at most 200 letters, and not blank.
CREATE TRIGGER pin_paper_is_one_line BEFORE INSERT ON pin
WHEN trim(NEW.paper, ' ' || char(9, 10, 11, 12, 13)) = ''
    OR NEW.paper GLOB '*[' || char(10, 13) || ']*'
    OR length(NEW.paper) > 200
BEGIN
    SELECT RAISE(ABORT, 'a paper is one line of 1 to 200 letters');
END;

-- Pinning to the paper where the memory already lives changes nothing.
CREATE TRIGGER pin_changes_the_paper BEFORE INSERT ON pin
WHEN NEW.paper IS (SELECT paper FROM pin WHERE memory = NEW.memory ORDER BY id DESC LIMIT 1)
BEGIN
    SELECT RAISE(ABORT, 'the memory already lives in that paper');
END;

CREATE TRIGGER pin_event AFTER INSERT ON pin
BEGIN
    INSERT INTO event (agent, action, memory, detail) VALUES (NEW.agent, 'pinned', NEW.memory, NEW.paper);
END;

CREATE TRIGGER pin_keep BEFORE UPDATE ON pin
BEGIN
    SELECT RAISE(ABORT, 'a pin cannot be changed');
END;

CREATE TRIGGER pin_keep_delete BEFORE DELETE ON pin
BEGIN
    SELECT RAISE(ABORT, 'a pin cannot be deleted');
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
