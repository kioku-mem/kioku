-- Schema version 6: memories and jots live in a task, and the words of a task are searched. A memory already had a
-- plain column for its task; from here on the column names a task that exists, in the drawer of the memory, and it
-- never changes. A jot gets the same column. The rules live here, so a writer that skips the program is refused too.

-- A memory names a task that exists, and lives in the drawer of that task.
CREATE TRIGGER memory_known_task BEFORE INSERT ON memory
WHEN NEW.task IS NOT NULL AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER memory_task_drawer BEFORE INSERT ON memory
WHEN NEW.task IS NOT NULL AND (SELECT drawer FROM task WHERE id = NEW.task) <> NEW.drawer
BEGIN
    SELECT RAISE(ABORT, 'a memory lives in the drawer of its task');
END;

-- The task of a memory is never changed. The rule that keeps a memory whole leaves this one to its own trigger, so
-- that the message of the refusal does not depend on which trigger runs first. The rule is made again after this
-- trigger, so it runs first and its clause about the task is what keeps it quiet.
CREATE TRIGGER memory_task_keep BEFORE UPDATE ON memory
WHEN OLD.uid LIKE '%-%' AND NEW.task IS NOT OLD.task
BEGIN
    SELECT RAISE(ABORT, 'the task of a memory cannot change');
END;

DROP TRIGGER memory_keep;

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
    SELECT RAISE(ABORT, 'a memory cannot be changed');
END;

CREATE INDEX memory_task ON memory (task, state) WHERE task IS NOT NULL;

-- A jot may name a task too, with the same rules.
ALTER TABLE jot ADD COLUMN task TEXT REFERENCES task (id);

CREATE TRIGGER jot_known_task BEFORE INSERT ON jot
WHEN NEW.task IS NOT NULL AND NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.task)
BEGIN
    SELECT RAISE(ABORT, 'unknown task');
END;

CREATE TRIGGER jot_task_drawer BEFORE INSERT ON jot
WHEN NEW.task IS NOT NULL AND (SELECT drawer FROM task WHERE id = NEW.task) <> NEW.drawer
BEGIN
    SELECT RAISE(ABORT, 'a jot lives in the drawer of its task');
END;

CREATE TRIGGER jot_task_keep BEFORE UPDATE ON jot
WHEN NEW.task IS NOT OLD.task
BEGIN
    SELECT RAISE(ABORT, 'the task of a jot cannot change');
END;

CREATE INDEX jot_task ON jot (task) WHERE task IS NOT NULL;

-- The words of the tasks: the title, the reason and every note, in one row for each task. The index keeps its own
-- copy of the text and names its task in a column that is not searched. The splitter is the one of the memories;
-- the program aligns it after this migration.
CREATE VIRTUAL TABLE task_fts USING fts5(
    title,
    why,
    notes,
    task UNINDEXED,
    tokenize = 'unicode61 remove_diacritics 2'
);

INSERT INTO task_fts (title, why, notes, task)
SELECT t.title, t.why,
    coalesce((SELECT group_concat(text, char(10)) FROM (SELECT text FROM task_note WHERE task = t.id ORDER BY id)), ''),
    t.id
FROM task AS t;

CREATE TRIGGER task_index AFTER INSERT ON task
BEGIN
    INSERT INTO task_fts (title, why, notes, task) VALUES (NEW.title, NEW.why, '', NEW.id);
END;

CREATE TRIGGER task_note_index AFTER INSERT ON task_note
BEGIN
    UPDATE task_fts
    SET notes = CASE WHEN notes = '' THEN NEW.text ELSE notes || char(10) || NEW.text END
    WHERE task = NEW.task;
END;
