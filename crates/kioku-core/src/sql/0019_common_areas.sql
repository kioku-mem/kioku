-- Schema version 19: common areas. The owner marks an area as common to the drawers under a folder of the house, or to
-- one drawer, and the mark is a row of common_area. Which drawers an area is common to is worked out when it is read:
-- nothing is copied, and closing or reopening an area, or adding a drawer, writes nothing here. A mark stays when its
-- area is closed; the database cannot tell, so what is common is judged when it is read. A writer that skips the
-- program is refused like any other, and every refusal says what to do instead. No rule that exists is changed: the
-- new rules sit on the new table and only look at the tasks, the drawers and the agents.

CREATE TABLE common_area (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    area TEXT NOT NULL REFERENCES task (id),
    folder TEXT
        CONSTRAINT common_area_folder_has_a_form CHECK (
            folder IS NULL
            OR (
                folder <> ''
                AND folder <> '.'
                AND folder NOT GLOB '/*'
                AND folder NOT GLOB '*/'
                AND folder NOT GLOB '*//*'
                AND folder NOT GLOB './*'
                AND folder NOT GLOB '*/./*'
                AND folder NOT GLOB '*/.'
                AND folder <> '..'
                AND folder NOT GLOB '../*'
                AND folder NOT GLOB '*/../*'
                AND folder NOT GLOB '*/..'
                AND folder NOT GLOB '*\*'
            )
        ),
    drawer TEXT REFERENCES drawer (id),
    agent TEXT NOT NULL REFERENCES agent (name),
    at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    CONSTRAINT common_area_is_of_a_folder_or_a_drawer CHECK ((folder IS NULL) <> (drawer IS NULL))
) STRICT;

CREATE UNIQUE INDEX common_area_folder_once ON common_area (area, folder) WHERE folder IS NOT NULL;
CREATE UNIQUE INDEX common_area_drawer_once ON common_area (area, drawer) WHERE drawer IS NOT NULL;

-- Only the owner marks. The program puts the name of the owner in the row; any other name is refused, and so is a name
-- that is not an agent.
CREATE TRIGGER common_area_by_the_owner BEFORE INSERT ON common_area
WHEN NOT EXISTS (SELECT 1 FROM agent WHERE name = NEW.agent AND kind = 'owner')
BEGIN
    SELECT RAISE(ABORT, 'only the owner marks an area as common: ask the owner, who uses `kioku admin common <area> --folder <path>` or `--drawer <drawer>`');
END;

-- Only an area is common, and a task that does not exist is not one.
CREATE TRIGGER common_area_on_an_area BEFORE INSERT ON common_area
WHEN NOT EXISTS (SELECT 1 FROM task WHERE id = NEW.area AND area = 1)
BEGIN
    SELECT RAISE(ABORT, 'the task ' || NEW.area || ' is not an area: only an area is common; mark the area it hangs from, or open an area with `kioku open --area <title> --name <name> --why <why>`');
END;

-- A closed area is common to nobody, so it is not marked; reopening it comes first.
CREATE TRIGGER common_area_on_a_live_area BEFORE INSERT ON common_area
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.area AND area = 1 AND state = 'closed')
BEGIN
    SELECT RAISE(ABORT, 'the area ' || NEW.area || ' is closed and a closed area is common to nobody: reopen it with `kioku reopen ' || NEW.area || ' --reason <why>` and mark it then');
END;

-- What lives in the personal or the internal drawer never becomes common.
CREATE TRIGGER common_area_not_of_a_personal_area BEFORE INSERT ON common_area
WHEN EXISTS (
    SELECT 1 FROM task AS t JOIN drawer AS d ON d.id = t.drawer
    WHERE t.id = NEW.area AND t.area = 1 AND d.class IN ('personal', 'system')
)
BEGIN
    SELECT RAISE(ABORT, 'the area ' || NEW.area || ' lives in a personal or internal drawer: what is personal never becomes common; keep it there');
END;

-- A mark points at a drawer that exists; the internal drawer is not one a person can name.
CREATE TRIGGER common_area_known_drawer BEFORE INSERT ON common_area
WHEN NEW.drawer IS NOT NULL
    AND NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer AND class <> 'system')
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer ''' || NEW.drawer || ''': a mark points at a drawer that exists; `kioku admin drawer list` lists them');
END;

-- Nothing is common to the personal drawer.
CREATE TRIGGER common_area_not_to_personal BEFORE INSERT ON common_area
WHEN EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer AND class = 'personal')
BEGIN
    SELECT RAISE(ABORT, 'the personal drawer is never common: what is common stays out of what is personal; mark a drawer of work or a folder');
END;

-- What lives in a drawer is already its own.
CREATE TRIGGER common_area_not_to_its_own_drawer BEFORE INSERT ON common_area
WHEN EXISTS (SELECT 1 FROM task WHERE id = NEW.area AND drawer = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'the area ' || NEW.area || ' lives in the drawer ' || NEW.drawer || ', its own drawer: what it holds is already there; mark another drawer or a folder');
END;

-- The same mark is not put twice.
CREATE TRIGGER common_area_not_twice BEFORE INSERT ON common_area
WHEN EXISTS (
    SELECT 1 FROM common_area
    WHERE area = NEW.area AND folder IS NEW.folder AND drawer IS NEW.drawer
)
BEGIN
    SELECT RAISE(ABORT, 'the area ' || NEW.area || ' is already marked with that folder or drawer: `kioku admin common` lists the marks');
END;

-- A mark is not changed: it is taken away and put again.
CREATE TRIGGER common_area_keep BEFORE UPDATE ON common_area
BEGIN
    SELECT RAISE(ABORT, 'a common mark is not changed: take it away with `kioku admin common <area> --folder <path> --remove` or `--drawer <drawer> --remove`, and mark again');
END;
