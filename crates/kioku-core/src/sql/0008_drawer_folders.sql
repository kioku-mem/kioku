-- Schema version 8: more folders for a drawer, a description for a drawer, and no alias for the drawers that have
-- no name of their own. A writer that skips the program is refused like any other.

-- The folders of a drawer besides its root. A folder belongs to one drawer, is a clean path below the house and is
-- never the root of a drawer or of the house.
CREATE TABLE drawer_folder (
    drawer TEXT NOT NULL REFERENCES drawer (id),
    path TEXT NOT NULL PRIMARY KEY
        CONSTRAINT drawer_folder_path_has_a_form CHECK (
            path <> ''
            AND path <> '.'
            AND path NOT GLOB '/*'
            AND path NOT GLOB '*/'
            AND path NOT GLOB '*//*'
            AND path NOT GLOB './*'
            AND path NOT GLOB '*/./*'
            AND path NOT GLOB '*/.'
            AND path <> '..'
            AND path NOT GLOB '../*'
            AND path NOT GLOB '*/../*'
            AND path NOT GLOB '*/..'
            AND path NOT GLOB '*\*'
        )
) STRICT, WITHOUT ROWID;

CREATE TRIGGER drawer_folder_known_drawer BEFORE INSERT ON drawer_folder
WHEN NOT EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer)
BEGIN
    SELECT RAISE(ABORT, 'unknown drawer');
END;

CREATE TRIGGER drawer_folder_not_personal BEFORE INSERT ON drawer_folder
WHEN EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer AND class IN ('personal', 'system'))
BEGIN
    SELECT RAISE(ABORT, 'the personal and the internal drawers have no folders');
END;

CREATE TRIGGER drawer_folder_not_a_root BEFORE INSERT ON drawer_folder
WHEN EXISTS (SELECT 1 FROM drawer WHERE path = NEW.path)
BEGIN
    SELECT RAISE(ABORT, 'a folder cannot be the root of a drawer');
END;

CREATE TRIGGER drawer_folder_keep BEFORE UPDATE ON drawer_folder
BEGIN
    SELECT RAISE(ABORT, 'a folder cannot be changed');
END;

-- The root of a new drawer is not the folder of another one.
CREATE TRIGGER drawer_root_not_a_folder BEFORE INSERT ON drawer
WHEN NEW.path IS NOT NULL AND EXISTS (SELECT 1 FROM drawer_folder WHERE path = NEW.path)
BEGIN
    SELECT RAISE(ABORT, 'the root of a drawer cannot be a folder of another drawer');
END;

-- The personal and the internal drawers take no alias.
CREATE TRIGGER drawer_alias_not_personal BEFORE INSERT ON drawer_alias
WHEN EXISTS (SELECT 1 FROM drawer WHERE id = NEW.drawer AND class IN ('personal', 'system'))
BEGIN
    SELECT RAISE(ABORT, 'the personal and the internal drawers take no alias');
END;

-- The description of a drawer, with who wrote it and when. It has at most three lines of at most 120 letters.
ALTER TABLE drawer ADD COLUMN description TEXT
    CONSTRAINT drawer_description_is_given CHECK (
        description IS NULL OR trim(description, ' ' || char(9, 10, 11, 12, 13)) <> ''
    );
ALTER TABLE drawer ADD COLUMN description_by TEXT REFERENCES agent (name);
ALTER TABLE drawer ADD COLUMN description_at TEXT;

CREATE TRIGGER drawer_description_limits_born BEFORE INSERT ON drawer
WHEN NEW.description IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a description has at most 3 lines')
    WHERE length(NEW.description) - length(replace(NEW.description, char(10), '')) > 2;
    SELECT RAISE(ABORT, 'a line of a description has at most 120 letters')
    WHERE EXISTS (
        WITH RECURSIVE parts (line, rest) AS (
            SELECT '', NEW.description || char(10)
            UNION ALL
            SELECT substr(rest, 1, instr(rest, char(10)) - 1), substr(rest, instr(rest, char(10)) + 1)
            FROM parts WHERE rest <> ''
        )
        SELECT 1 FROM parts WHERE length(line) > 120
    );
END;

CREATE TRIGGER drawer_description_limits_written BEFORE UPDATE OF description ON drawer
WHEN NEW.description IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a description has at most 3 lines')
    WHERE length(NEW.description) - length(replace(NEW.description, char(10), '')) > 2;
    SELECT RAISE(ABORT, 'a line of a description has at most 120 letters')
    WHERE EXISTS (
        WITH RECURSIVE parts (line, rest) AS (
            SELECT '', NEW.description || char(10)
            UNION ALL
            SELECT substr(rest, 1, instr(rest, char(10)) - 1), substr(rest, instr(rest, char(10)) + 1)
            FROM parts WHERE rest <> ''
        )
        SELECT 1 FROM parts WHERE length(line) > 120
    );
END;
