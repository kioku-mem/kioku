-- Accept Windows absolute file paths (drive letter with backslash or slash, and UNC or extended-length paths) in
-- task_step_close_needs_a_proof, alongside Unix paths. Every BEFORE INSERT trigger on task_step created after it is
-- recreated in the same order so trigger priority stays unchanged and task_step_session_has_a_form remains last.

DROP TRIGGER task_step_session_has_a_form;
DROP TRIGGER task_step_area_not_closed_over_owner_tasks;
DROP TRIGGER task_step_area_reopens_with_its_own_name;
DROP TRIGGER task_step_area_not_taken;
DROP TRIGGER task_step_owner_children_are_not_passed_on;
DROP TRIGGER task_step_owner_close_needs_the_phrase;
DROP TRIGGER task_step_reopen_no_twin;
DROP TRIGGER task_step_one_active;
DROP TRIGGER task_step_reopen_needs_a_reason;
DROP TRIGGER task_step_reopen_by_the_closer;
DROP TRIGGER task_step_reopen_needs_closed;
DROP TRIGGER task_step_children_to_a_place;
DROP TRIGGER task_step_children_to_only_abandoned;
DROP TRIGGER task_step_done_needs_closed_children;
DROP TRIGGER task_step_close_needs_a_proof;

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
                OR NEW.proof GLOB 'path [A-Za-z]:\?*'
                OR NEW.proof GLOB 'path [A-Za-z]:/?*'
                OR NEW.proof GLOB 'path \\?*'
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

CREATE TRIGGER task_step_owner_children_are_not_passed_on BEFORE INSERT ON task_step
WHEN NEW.action = 'close' AND NEW.children_to IS NOT NULL
    AND EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'agent')
    AND EXISTS (SELECT 1 FROM task WHERE parent = NEW.task AND for_owner = 1 AND state <> 'closed')
BEGIN
    SELECT RAISE(ABORT, 'a task that waits for the owner is not passed on with children_to: ' || (
        SELECT id FROM task WHERE parent = NEW.task AND for_owner = 1 AND state <> 'closed' ORDER BY id LIMIT 1
    ) || ' needs the phrase of the owner to move: kioku move <task> --to <task> --reason <why> --ok <phrase> first, or the owner closes the mother');
END;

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

CREATE TRIGGER task_step_session_has_a_form BEFORE INSERT ON task_step
WHEN NEW.session IS NOT NULL
    AND (length(NEW.session) NOT BETWEEN 1 AND 128 OR NEW.session GLOB '*[^A-Za-z0-9_-]*')
BEGIN
    SELECT RAISE(ABORT, 'a session is 1 to 128 letters, digits, - and _');
END;
