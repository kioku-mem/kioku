-- The rows that every case of map_cases.sql starts from, written to a house that has the owner pat, the agents ana, kai
-- (who may write in the personal drawer), wil (a worker) and tia (tied to the drawer work), and the drawers home,
-- work, other, personal and system.
INSERT INTO memory (id, drawer, kind, title, body, owner) VALUES
    (1, 'work', 'knowledge', 'Alpha title', 'Alpha uses Beta in work. Beta runs on Gamma.', 'ana'),
    (2, 'personal', 'knowledge', 'Private', 'Private note about Alpha and Beta.', 'kai'),
    (3, 'work', 'knowledge', 'Third', 'Alpha again.', 'ana'),
    (4, 'other', 'knowledge', 'Foreign', 'Delta in other.', 'ana'),
    (5, 'home', 'knowledge', 'Home note', 'Nimbus is in home.', 'pat'),
    (6, 'system', 'knowledge', 'System', 'system note', 'pat'),
    (7, 'work', 'knowledge', 'Second', 'Alpha does not use Beta any more. Gamma hosts Beta.', 'ana');
INSERT INTO supersession (old, new, agent, reason) VALUES (3, 1, 'ana', 'The first one says it better');
INSERT INTO thing (id, drawer, name, plain, kind, agent) VALUES
    (1, 'work', 'Alpha', 'alpha', 'program', 'ana'),
    (2, 'work', 'Beta', 'beta', 'program', 'ana'),
    (3, 'work', 'Gamma', 'gamma', 'machine', 'ana'),
    (4, 'work', 'Orion', 'orion', 'company', 'ana'),
    (5, 'work', 'Orion SL', 'orion sl', 'data', 'ana'),
    (10, 'work', 'Orion', 'orion', 'site', 'ana'),
    (6, 'other', 'Delta', 'delta', 'program', 'ana'),
    (7, 'home', 'Nimbus', 'nimbus', 'machine', 'pat'),
    (8, 'personal', 'Secret', 'secret', NULL, 'kai'),
    (12, 'work', 'Orion Group', 'orion group', 'company', 'ana'),
    (11, 'work', 'Orion Old', 'orion old', 'company', 'ana');
INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) VALUES
    (1, 'uses', 2, 'done', 1, 'Alpha uses Beta', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana'),
    (2, 'runs_on', 3, 'done', 1, 'Beta runs on Gamma', (SELECT substr(created_at, 1, 10) FROM memory WHERE id = 1), 'ana');
INSERT INTO mention (memory, thing, agent, by_cable) VALUES (1, 1, 'ana', 1), (1, 2, 'ana', 1), (1, 3, 'ana', 1);
INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES
    (1, 'part_of', 3, 'decided', 'doc.md', 'Alpha is part of Gamma', '2026-06-10', 'pat');
