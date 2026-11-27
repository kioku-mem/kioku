-- Schema version 2: the search index. The text of a memory is indexed by words in a table that reads its content
-- from the memory table, and a trigger indexes every new memory in the same transaction that writes it.

CREATE VIRTUAL TABLE memory_fts USING fts5(
    title,
    body,
    content = 'memory',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER memory_index AFTER INSERT ON memory
BEGIN
    INSERT INTO memory_fts (rowid, title, body) VALUES (NEW.id, NEW.title, NEW.body);
END;

INSERT INTO memory_fts (memory_fts) VALUES ('rebuild');

INSERT INTO meta (key, value) VALUES ('search_tokenizer', 'unicode61');
