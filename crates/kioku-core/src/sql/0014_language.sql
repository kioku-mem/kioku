-- Schema version 8: the language of the house. It is a row of meta with the key `language`: one word of lowercase
-- letters, `none` for a house that says no language. The program knows which words are languages; the database only
-- keeps the form of the word and keeps the row from being lost, so a writer that skips the program is refused too.

CREATE TRIGGER language_has_a_form_on_insert BEFORE INSERT ON meta
WHEN NEW.key = 'language' AND (length(NEW.value) NOT BETWEEN 1 AND 32 OR NEW.value GLOB '*[^a-z]*')
BEGIN
    SELECT RAISE(ABORT, 'the language of the house is one word of 1 to 32 lowercase letters');
END;

CREATE TRIGGER language_has_a_form_on_update BEFORE UPDATE ON meta
WHEN NEW.key = 'language' AND (length(NEW.value) NOT BETWEEN 1 AND 32 OR NEW.value GLOB '*[^a-z]*')
BEGIN
    SELECT RAISE(ABORT, 'the language of the house is one word of 1 to 32 lowercase letters');
END;

CREATE TRIGGER language_is_not_deleted BEFORE DELETE ON meta
WHEN OLD.key = 'language'
BEGIN
    SELECT RAISE(ABORT, 'the language of the house cannot be removed');
END;

CREATE TRIGGER language_is_not_renamed BEFORE UPDATE OF key ON meta
WHEN OLD.key = 'language' AND NEW.key <> 'language'
BEGIN
    SELECT RAISE(ABORT, 'the language of the house cannot be removed');
END;

INSERT INTO meta (key, value) VALUES ('language', 'none');
