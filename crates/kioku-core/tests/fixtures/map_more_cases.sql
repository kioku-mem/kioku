-- More cases, in the format of map_cases.sql, for the rules that those cases leave out: the internal drawer, the dates that
-- the database puts, what is not deleted or changed, and the two unique indexes of the aliases and the cables.

-- CASE X01 | fail | unknown drawer 'nowhere' | a thing in a drawer that does not exist
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('nowhere', 'Omega', 'omega', 'program', 'ana');
-- CASE X02 | fail | unknown drawer 'system' | a thing in the internal drawer
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('system', 'Omega', 'omega', 'program', 'ana');
-- CASE X03 | fail | the date of a thing is put by the database | a thing with a date of its own
INSERT INTO thing (drawer, name, plain, kind, agent, at) VALUES ('work', 'Omega', 'omega', 'program', 'ana', '2020-01-01T00:00:00.000Z');
-- CASE X04 | fail | an alias is given by an agent that is not a worker | an alias given by a worker
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 1, 'wil');
-- CASE X05 | fail | the date of an alias is put by the database | an alias with a date of its own
INSERT INTO thing_alias (thing, alias, plain, memory, agent, at) VALUES (1, 'Al', 'al', 1, 'ana', '2020-01-01T00:00:00.000Z');
-- CASE X06 | fail | an alias is not deleted | deleting an alias
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 1, 'ana');
DELETE FROM thing_alias WHERE alias = 'Al';
-- CASE X07 | fail | the date of a cable is put by the database | a cable with a date of its own
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent, at)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana', '2020-01-01T00:00:00.000Z');
-- CASE X08 | fail | the date of a mention is put by the database | a mention with a date of its own
INSERT INTO mention (memory, thing, agent, by_cable, at) VALUES (7, 1, 'ana', 0, '2020-01-01T00:00:00.000Z');
-- CASE X09 | fail | a mention keeps its memory, who said it and when | changing who said a mention
UPDATE mention SET agent = 'kai' WHERE memory = 1 AND thing = 1;
-- CASE X10 | fail | a move is not deleted | deleting a move
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (6, 'other', 'work', 'pat');
DELETE FROM thing_move;
-- CASE X11 | fail | UNIQUE constraint failed | the same alias twice for a thing
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 1, 'ana');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'AL', 'al', 7, 'ana');
-- CASE X12 | fail | UNIQUE constraint failed | the same live cable twice
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 2, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE X13 | ok |  | a cable that was retired can be said again
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE id = 1;
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 2, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE X14 | fail | is internal | an alias from a memory of the internal drawer
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 6, 'ana');
-- CASE X15 | fail | is internal | a cable from a memory of the internal drawer
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 3, 'done', 6, 'system note', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 6), 'ana');
-- CASE X16 | fail | and not internal | a mention of a memory of the internal drawer
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (6, 1, 'ana', 0);
-- CASE X17 | fail | the owner moves a thing | moving a thing to the internal drawer
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (6, 'other', 'system', 'pat');
-- CASE X18 | ok |  | a cable with a second phrase that is in the memory
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, phrase2, said_on, agent)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', 'Beta runs on Gamma', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE X19 | fail | the phrase of a cable is copied | a second phrase that is not in the memory
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, phrase2, said_on, agent)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', 'Beta flies over Gamma', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
