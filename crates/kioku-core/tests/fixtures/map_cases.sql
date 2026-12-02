-- Each case: "-- CASE id | ok or fail | text that the refusal carries (empty if ok) | what it shows".
-- A case runs in a copy of the same house: ok means no statement is refused, fail means a statement is refused with
-- the text that is given. The statements are written by hand against the database, without the program.

-- CASE T01 | ok |  | a plain thing goes in
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'Epsilon', 'epsilon', 'program', 'ana');
-- CASE T02 | fail | thing_plain_has_a_form | the plain form with a tab and a line break
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'W1', char(9) || 'w1' || char(10), 'program', 'ana');
-- CASE T03 | fail | thing_plain_has_a_form | the plain form with an accent and quotes
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'W2', char(225, 171) || 'quoted' || char(187), 'program', 'ana');
-- CASE T04 | fail | thing_plain_has_a_form | the plain form with a capital
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'W3', 'Capital', 'program', 'ana');
-- CASE T05 | fail | thing_name_has_a_form | a name with a line break
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'a' || char(10) || 'b', 'ab', 'program', 'ana');
-- CASE T06 | fail | a merge is made by the owner | a merge date that is not a date
UPDATE thing SET merged_at = 'yesterday', merged_by = 'wil', merged_into = 1 WHERE id = 3;
-- CASE T07 | fail | a merge is made by the owner | a merge by someone who is not the owner, with a good date
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'ana', merged_into = 1 WHERE id = 3;
-- CASE T08 | fail | a merge is made by the owner | a merge with a good date that is not the hour of the database
UPDATE thing SET merged_at = '2020-01-01T00:00:00.000Z', merged_by = 'pat', merged_into = 1 WHERE id = 3;
-- CASE T09 | ok |  | a merge of a thing into another: the owner, with the hour of the database
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 3;
-- CASE T10 | fail | a thing keeps its name | changing the number of a thing
UPDATE thing SET id = 99 WHERE id = 6;
-- CASE T11 | fail | a thing keeps its name | changing the name of a thing
UPDATE thing SET name = 'Other' WHERE id = 6;
-- CASE T12 | fail | a thing is not deleted | deleting a thing
DELETE FROM thing WHERE id = 6;
-- CASE T13 | fail | unknown drawer | an agent tied to a drawer makes a thing in another drawer
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('other', 'Zeta', 'zeta', 'program', 'tia');
-- CASE T14 | ok |  | an agent tied to a drawer makes a thing in its own drawer
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'Zeta', 'zeta', 'program', 'tia');
-- CASE T15 | fail | not a worker | a worker makes a thing
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'Eta', 'eta', 'program', 'wil');
-- CASE T16 | fail | only the owner fixes | a fixed thing from someone who is not the owner
INSERT INTO thing (drawer, name, plain, kind, agent, fixed) VALUES ('work', 'Eta', 'eta', 'program', 'ana', 1);
-- CASE T17 | ok |  | a fixed thing from the owner
INSERT INTO thing (drawer, name, plain, kind, agent, fixed) VALUES ('work', 'Eta', 'eta', 'program', 'pat', 1);
-- CASE T18 | fail | personal drawer is for who may write | a personal thing from an agent that may not write in the personal drawer
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('personal', 'Theta', 'theta', NULL, 'ana');
-- CASE T19 | fail | UNIQUE constraint failed | two things with the same plain name and kind in a drawer
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', 'ALPHA', 'alpha', 'program', 'ana');
-- CASE T20 | fail | a thing is born whole | a thing born merged
INSERT INTO thing (drawer, name, plain, kind, agent, merged_at, merged_by, merged_into) VALUES ('work', 'Iota', 'iota', 'program', 'ana', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 'pat', 1);
-- CASE T21 | fail | a thing has one kind | changing a kind that is already set
UPDATE thing SET kind = 'data' WHERE id = 1;
-- CASE T22 | ok |  | setting the kind of a thing that has none
UPDATE thing SET kind = 'person' WHERE id = 8;
-- CASE T23 | fail | a merge is made by the owner | merging a personal thing into another drawer
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 8;
-- CASE T24 | fail | a merge is not undone | undoing a merge
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 3;
UPDATE thing SET merged_at = NULL, merged_by = NULL, merged_into = NULL WHERE id = 3;
-- CASE T25 | fail | a merge is made by the owner | merging into a thing that is already merged
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 3;
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 3 WHERE id = 2;
-- CASE V01 | ok |  | moving a thing: the owner, from a drawer of work to another
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (6, 'other', 'work', 'pat');
-- CASE V02 | fail | the owner moves a thing | moving a thing out of the personal drawer to a public one
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (8, 'personal', 'work', 'pat');
-- CASE V03 | fail | the owner moves a thing | moving a thing into the personal drawer
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (1, 'work', 'personal', 'pat');
-- CASE V04 | fail | the owner moves a thing | moving a thing that is already merged
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 3;
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (3, 'work', 'other', 'pat');
-- CASE V05 | fail | the owner moves a thing | moving by someone who is not the owner
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (6, 'other', 'work', 'ana');
-- CASE V06 | fail | already a thing with that name | moving to a drawer where that name and kind already are
INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('other', 'Alpha', 'alpha', 'program', 'ana');
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (1, 'work', 'other', 'pat');
-- CASE V07 | fail | a thing changes drawer with a move | changing the drawer of a thing with the row of the move of another thing
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (6, 'other', 'work', 'pat');
UPDATE thing SET drawer = 'other' WHERE id = 2;
-- CASE V08 | fail | a thing changes drawer with a move | changing the drawer of a thing by hand
UPDATE thing SET drawer = 'other' WHERE id = 2;
-- CASE V09 | fail | the date of a move is put by the database | a move with a date that is not the hour of the database
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent, at) VALUES (6, 'other', 'work', 'pat', '2020-01-01T00:00:00.000Z');
-- CASE V10 | fail | a move is not changed | changing a move
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (6, 'other', 'work', 'pat');
UPDATE thing_move SET to_drawer = 'home';
-- CASE V11 | ok |  | the thing of a move stays in the new drawer
INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (6, 'other', 'work', 'pat');
SELECT CASE WHEN (SELECT drawer FROM thing WHERE id = 6) = 'work' THEN 1 ELSE json('x') END;
-- CASE A01 | ok |  | an alias from a current memory
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 1, 'ana');
-- CASE A02 | fail | thing_alias_plain_has_a_form | an alias with a badly formed plain form
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'Al', 1, 'ana');
-- CASE A03 | fail | personal | a personal memory by an agent without permission, on a thing of home
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (7, 'the box', 'the box', 2, 'ana');
-- CASE A04 | ok |  | a personal memory with an agent that has permission, on a personal thing
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (8, 'the box', 'the box', 2, 'kai');
-- CASE A05 | ok |  | an alias given by a personal memory does not hide the same alias for a thing of work
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (8, 'the box', 'the box', 2, 'kai');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'The Box', 'the box', 1, 'ana');
-- CASE A06 | fail | already a thing or an alias | an alias that is already the name of another thing of the drawer
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Beta', 'beta', 1, 'ana');
-- CASE A07 | fail | already a thing or an alias | an alias that is already an alias of another thing of home, given outside the personal drawer
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (7, 'k', 'k', 5, 'pat');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'K', 'k', 1, 'ana');
-- CASE A08 | ok |  | the alias of the owner with no memory is let through even if the name is another thing's
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (5, 'Orion', 'orion', NULL, 'pat');
-- CASE A09 | fail | only by the owner | an alias with no memory from someone who is not the owner
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', NULL, 'ana');
-- CASE A10 | fail | is not current | an alias from a memory that was replaced
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 3, 'ana');
-- CASE A11 | fail | tied to some drawers | an agent tied to a drawer with a thing of another drawer
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (6, 'D', 'd', 4, 'tia');
-- CASE A12 | fail | does not exist or is merged | an alias of a merged thing
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 3;
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (3, 'G', 'g', 1, 'ana');
-- CASE A13 | fail | what is personal does not cross | a personal thing with a memory of work
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (8, 'S', 's', 1, 'kai');
-- CASE A14 | ok |  | a personal thing with no memory (the owner, when two personal things are merged)
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (8, 'S', 's', NULL, 'pat');
-- CASE A15 | fail | an alias is not changed | changing an alias
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 1, 'ana');
UPDATE thing_alias SET alias = 'Bl';
-- CASE A16 | fail | an alias moves to another thing only | moving an alias by hand with no merge
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Al', 'al', 1, 'ana');
UPDATE thing_alias SET thing = 2;
-- CASE A17 | fail | personal | a personal memory by an agent without permission, on a personal thing
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (8, 'the box', 'the box', 2, 'ana');
-- CASE A18 | fail | is for a personal thing | a personal memory gives an alias to a thing of home
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (7, 'the box', 'the box', 2, 'kai');
-- CASE A19 | fail | is for a personal thing | a personal memory gives an alias to a thing of work
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'the box', 'the box', 2, 'kai');
-- CASE A20 | ok |  | an agent tied to work gives an alias that is the name of a thing of home
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Nimbus', 'nimbus', 1, 'tia');
-- CASE A21 | fail | already a thing or an alias | an agent that is not tied gives an alias that is the name of a thing of home
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Nimbus', 'nimbus', 1, 'ana');
-- CASE A22 | fail | already a thing or an alias | an agent tied to work and to home gives an alias that is the name of a thing of home
INSERT INTO agent (name, kind, personal) VALUES ('tom', 'agent', 0);
INSERT INTO agent_drawer (agent, drawer) VALUES ('tom', 'work'), ('tom', 'home');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'Nimbus', 'nimbus', 1, 'tom');
-- CASE A23 | ok |  | an agent tied to work gives an alias that is already an alias of a thing of home
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (7, 'k', 'k', 5, 'pat');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'K', 'k', 1, 'tia');
-- CASE A24 | fail | already a thing or an alias | an agent tied to work and to home gives an alias that is already an alias of a thing of home
INSERT INTO agent (name, kind, personal) VALUES ('tom', 'agent', 0);
INSERT INTO agent_drawer (agent, drawer) VALUES ('tom', 'work'), ('tom', 'home');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (7, 'k', 'k', 5, 'pat');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, 'K', 'k', 1, 'tom');
-- CASE C01 | ok |  | a plain cable from a current memory
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE C02 | fail | a cable is born live | born retired with a date that is not a date
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent, retired_at, retired_by, retired_from, retired_phrase)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana', 'not-a-date', 'wil', 2, 'x');
-- CASE C03 | fail | a cable is born live | born retired with a good date
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent, retired_at, retired_by)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 'wil');
-- CASE C04 | fail | cable_phrase_has_a_form | a phrase of a tab and a line break
INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent)
VALUES (2, 'uses', 3, 'done', 'doc.md', char(9) || char(10), '2026-12-01', 'pat');
-- CASE C05 | fail | cable_paper_has_a_form | a paper with a control character
INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent)
VALUES (2, 'uses', 3, 'done', 'doc' || char(10) || '.md', 'x', '2026-12-01', 'pat');
-- CASE C06 | fail | a paper is the origin only when the owner | a paper as the origin by someone who is not the owner
INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent)
VALUES (2, 'uses', 3, 'done', 'doc.md', 'x', '2026-12-01', 'ana');
-- CASE C07 | ok |  | a paper as the origin by the owner
INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent)
VALUES (2, 'uses', 3, 'done', 'doc2.md', 'x', '2026-12-01', 'pat');
-- CASE C08 | fail | is not current | a cable from a replaced memory
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 3, 'done', 3, 'Alpha again.', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 3), 'ana');
-- CASE C09 | fail | the phrase of a cable is copied | a phrase that is not in the memory
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha loves Gamma', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE C10 | fail | the day of a cable from a memory | a day that is not the day of the memory
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', '2020-01-01', 'ana');
-- CASE C11 | fail | the day of a cable from a memory | the day left out
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, agent)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', 'ana');
-- CASE C12 | fail | tied to some drawers | an agent tied to a drawer with a thing of another drawer
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 6, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'tia');
-- CASE C13 | fail | what is personal does not cross | a personal thing with a memory of work
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 8, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE C14 | fail | what is personal does not cross | a personal memory by an agent without permission
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 2, 'trial', 2, 'Private note about Alpha and Beta.', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 2), 'ana');
-- CASE C15 | ok |  | a personal memory by an agent with permission
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 2, 'trial', 2, 'Private note about Alpha and Beta.', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 2), 'kai');
-- CASE C16 | fail | a cable is not changed | changing the phrase of a cable
UPDATE cable SET phrase = 'other' WHERE id = 1;
-- CASE C17 | fail | a cable changes an end only | moving an end by hand with no merge
UPDATE cable SET to_thing = 4 WHERE id = 1;
-- CASE C18 | fail | a cable is not deleted | deleting a cable
DELETE FROM cable WHERE id = 1;
-- CASE C19 | ok |  | retiring a cable by an agent
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE id = 1;
-- CASE C20 | fail | a cable is retired once | retiring twice
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE id = 1;
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'pat' WHERE id = 1;
-- CASE C21 | fail | a cable is retired once | putting back a retired cable
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE id = 1;
UPDATE cable SET retired_at = NULL, retired_by = NULL WHERE id = 1;
-- CASE C22 | fail | a cable is retired once | retired by a worker
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'wil' WHERE id = 1;
-- CASE C23 | fail | a cable is retired once | retired with an hour that is not the hour of the database
UPDATE cable SET retired_at = '2020-01-01T00:00:00.000Z', retired_by = 'ana' WHERE id = 1;
-- CASE C24 | fail | a cable is retired once | an agent retires the cable of a paper
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE paper = 'doc.md';
-- CASE C25 | ok |  | the owner retires the cable of a paper
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'pat' WHERE paper = 'doc.md';
-- CASE C26 | fail | cable_retired_phrase_has_a_form | retired with an empty phrase
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana', retired_from = 7, retired_phrase = '' WHERE id = 1;
-- CASE C27 | ok |  | retired with the phrase of another current memory
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana', retired_from = 7, retired_phrase = 'Alpha does not use Beta any more' WHERE id = 1;
-- CASE C28 | fail | a cable is retired from another memory only with a phrase | retired with a phrase that is not in that memory
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana', retired_from = 7, retired_phrase = 'Alpha loves Beta' WHERE id = 1;
-- CASE C29 | fail | a cable is retired from another memory only with a phrase | retired from a personal memory a cable that is not personal
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'kai', retired_from = 2, retired_phrase = 'Private note' WHERE id = 1;
-- CASE C30 | fail | a cable is retired from another memory only with a phrase | retired from a memory of work a personal cable
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 2, 'trial', 2, 'Private note about Alpha and Beta.', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 2), 'kai');
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'kai', retired_from = 7, retired_phrase = 'Gamma hosts Beta' WHERE memory = 2;
-- CASE C31 | fail | a cable is retired once | a cable of a personal memory retired by someone without permission
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 2, 'trial', 2, 'Private note about Alpha and Beta.', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 2), 'kai');
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE memory = 2;
-- CASE C32 | fail | tied to some drawers | an agent tied to a drawer retires a cable of another drawer
INSERT INTO thing (id, drawer, name, plain, kind, agent) VALUES (20, 'other', 'Omega', 'omega', 'program', 'ana');
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (6, 'uses', 20, 'done', 4, 'Delta in other.', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 4), 'ana');
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'tia' WHERE memory = 4;
-- CASE C34 | fail | a cable is born live | born with only the phrase of the retirement
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent, retired_phrase)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana', 'x');
-- CASE C35 | fail | cable_not_itself | a cable from a thing to itself
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 1, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE C36 | fail | cable_kind_is_listed | a kind of cable that is not in the list
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'loves', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE C37 | fail | a cable joins two things that exist and are not merged | a cable to a merged thing
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 3;
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
-- CASE C38 | fail | a cable is declared by an agent that is not a worker | a cable declared by hand as confirmed
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent, confirmed)
VALUES (1, 'uses', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana', 1);
-- CASE M01 | ok |  | a mention of a current memory
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (7, 1, 'ana', 0);
-- CASE M02 | fail | a mention is born live | born retired
INSERT INTO mention (memory, thing, agent, by_cable, retired_at, retired_by) VALUES (7, 1, 'ana', 1, 'not-a-date', 'wil');
-- CASE M03 | fail | a mention is born live | born retired: the badly formed date is refused by its form already
INSERT INTO mention (memory, thing, agent, by_cable, retired_at, retired_by) VALUES (7, 1, 'ana', 1, 'not-a-date', 'ana');
-- CASE M04 | fail | a mention changes in three ways | retired by a worker
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'wil' WHERE memory = 1 AND thing = 2;
-- CASE M05 | ok |  | retired by an agent
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE memory = 1 AND thing = 2;
-- CASE M06 | fail | a mention changes in three ways | retiring the mention of a personal memory by someone without permission
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (2, 2, 'kai', 1);
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE memory = 2 AND thing = 2;
-- CASE M07 | ok |  | retiring the mention of a personal memory by someone with permission
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (2, 2, 'kai', 1);
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'kai' WHERE memory = 2 AND thing = 2;
-- CASE M08 | fail | a mention changes in three ways | retiring a mention that was said by hand
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (7, 1, 'ana', 0);
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE memory = 7 AND thing = 1;
-- CASE M09 | fail | a mention changes in three ways | putting back a mention of a merged thing
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE memory = 1 AND thing = 3;
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 1 WHERE id = 3;
UPDATE mention SET retired_at = NULL, retired_by = NULL WHERE memory = 1 AND thing = 3;
-- CASE M10 | ok |  | putting back a mention of a thing that is not merged
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE memory = 1 AND thing = 3;
UPDATE mention SET retired_at = NULL, retired_by = NULL WHERE memory = 1 AND thing = 3;
-- CASE M11 | fail | personal | a mention of a personal memory by someone without permission
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (2, 7, 'ana', 0);
-- CASE M12 | ok |  | the same by someone with permission
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (2, 7, 'kai', 0);
-- CASE M13 | fail | what is personal does not cross | a personal thing with a memory of work
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (7, 8, 'kai', 0);
-- CASE M14 | fail | tied to some drawers | an agent tied to a drawer mentions a thing of another drawer
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (7, 6, 'tia', 0);
-- CASE M15 | fail | a mention changes in three ways | what was said by hand does not go back to being only of a cable
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (7, 1, 'ana', 0);
UPDATE mention SET by_cable = 1 WHERE memory = 7 AND thing = 1;
-- CASE M16 | fail | a mention is not deleted | deleting a mention
DELETE FROM mention WHERE memory = 1 AND thing = 1;
-- CASE M17 | fail | a mention moves to another thing only | moving a mention by hand with no merge
UPDATE mention SET thing = 4 WHERE memory = 1 AND thing = 3;
-- CASE M18 | fail | a mention is born live | born with only who retired it
INSERT INTO mention (memory, thing, agent, by_cable, retired_by) VALUES (7, 1, 'ana', 1, 'ana');
-- CASE M19 | fail | a mention joins a memory | a mention of a replaced memory
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (3, 1, 'ana', 0);
-- CASE G01 | ok |  | merging thing 4 into thing 5 from end to end (cables, mentions, aliases, a chain and a repeated name)
-- setup: thing 11 is already merged into 4; cables that will end on themselves and repeated ones; repeated mentions and aliases
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (4, 'ori', 'ori', NULL, 'pat'), (4, 'ono', 'ono', NULL, 'pat');
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (5, 'ori', 'ori', NULL, 'pat');
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) VALUES
    (4, 'part_of', 5, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana'),
    (4, 'uses', 2, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana'),
    (5, 'uses', 2, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana'),
    (3, 'part_of', 4, 'done', 1, 'Beta runs on Gamma', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (1, 4, 'ana', 1), (1, 5, 'ana', 0), (7, 4, 'ana', 1);
UPDATE mention SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'ana' WHERE memory = 1 AND thing = 4;
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 4 WHERE id = 11;
-- the merge, in the order the program uses
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 5 WHERE id = 4;
UPDATE thing SET merged_into = 5 WHERE merged_into = 4;
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'pat'
 WHERE retired_at IS NULL AND ((from_thing = 4 AND to_thing = 5) OR (from_thing = 5 AND to_thing = 4));
UPDATE cable SET retired_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), retired_by = 'pat'
 WHERE retired_at IS NULL AND (from_thing = 4 OR to_thing = 4) AND EXISTS (
    SELECT 1 FROM cable AS o WHERE o.retired_at IS NULL AND o.id <> cable.id
        AND o.from_thing = CASE WHEN cable.from_thing = 4 THEN 5 ELSE cable.from_thing END
        AND o.to_thing = CASE WHEN cable.to_thing = 4 THEN 5 ELSE cable.to_thing END
        AND o.kind = cable.kind AND o.state = cable.state AND o.agent = cable.agent
        AND o.memory IS cable.memory AND o.paper IS cable.paper);
UPDATE cable SET from_thing = CASE WHEN from_thing = 4 THEN 5 ELSE from_thing END,
                 to_thing = CASE WHEN to_thing = 4 THEN 5 ELSE to_thing END
 WHERE (from_thing = 4 OR to_thing = 4) AND NOT (from_thing IN (4, 5) AND to_thing IN (4, 5));
UPDATE mention SET retired_at = NULL, retired_by = NULL
 WHERE thing = 5 AND retired_at IS NOT NULL
   AND EXISTS (SELECT 1 FROM mention AS x WHERE x.thing = 4 AND x.memory = mention.memory AND x.retired_at IS NULL);
UPDATE mention SET thing = 5 WHERE thing = 4
   AND NOT EXISTS (SELECT 1 FROM mention AS y WHERE y.memory = mention.memory AND y.thing = 5);
UPDATE thing_alias SET thing = 5 WHERE thing = 4 AND plain <> 'orion sl'
   AND NOT EXISTS (SELECT 1 FROM thing_alias AS y WHERE y.thing = 5 AND y.plain = thing_alias.plain);
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (5, 'Orion', 'orion', NULL, 'pat');
-- what has to have happened
SELECT CASE WHEN (SELECT merged_into FROM thing WHERE id = 11) = 5 THEN 1 ELSE json('x') END;
SELECT CASE WHEN (SELECT count(*) FROM cable WHERE (from_thing = 4 OR to_thing = 4) AND retired_at IS NULL) = 0 THEN 1 ELSE json('x') END;
SELECT CASE WHEN (SELECT count(*) FROM cable WHERE from_thing = 5 AND to_thing = 2 AND kind = 'uses' AND retired_at IS NULL) = 1 THEN 1 ELSE json('x') END;
SELECT CASE WHEN (SELECT count(*) FROM mention WHERE thing = 5 AND retired_at IS NULL) = 2 THEN 1 ELSE json('x') END;
SELECT CASE WHEN (SELECT count(*) FROM thing_alias WHERE thing = 5 AND plain IN ('ori', 'ono', 'orion')) = 3 THEN 1 ELSE json('x') END;
-- CASE G02 | fail | a merge is not undone | a merged thing that moves to a chain other than the one of its merge
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 5 WHERE id = 4;
UPDATE thing SET merged_into = 12 WHERE id = 4;
-- CASE G03 | ok |  | merging in a chain: a into b and b into c, and what was merged into a ends in c
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 4 WHERE id = 11;
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 5 WHERE id = 4;
UPDATE thing SET merged_into = 5 WHERE merged_into = 4;
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 12 WHERE id = 5;
UPDATE thing SET merged_into = 12 WHERE merged_into = 5;
SELECT CASE WHEN (SELECT count(*) FROM thing WHERE merged_into = 12) = 3 THEN 1 ELSE json('x') END;
-- CASE G04 | fail | a merge is made by the owner | merging a thing into itself or into one that is already merged
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 5 WHERE id = 4;
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 4 WHERE id = 12;
-- CASE G05 | fail | a cable changes an end only | moving the end of a cable to the wrong thing after a merge
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 5 WHERE id = 4;
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) VALUES
    (1, 'part_of', 3, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
UPDATE cable SET to_thing = 12 WHERE from_thing = 1 AND to_thing = 3 AND kind = 'part_of';
-- CASE D01 | ok |  | the migration leaves the version of the plain form rule in meta
SELECT CASE WHEN (SELECT value FROM meta WHERE key = 'plain_version') = '1' THEN 1 ELSE json('x') END;
