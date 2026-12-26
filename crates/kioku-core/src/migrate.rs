//! The schema and its migrations. Each migration runs in one short transaction that takes the write turn first.

use crate::error::{Error, Result};
use crate::tokenizer;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// The migrations, in order. Migration `n` takes the schema from version `n - 1` to version `n`.
const MIGRATIONS: [&str; 25] = [
    include_str!("sql/0001_base.sql"),
    include_str!("sql/0002_search.sql"),
    include_str!("sql/0003_supersede.sql"),
    include_str!("sql/0004_jots.sql"),
    include_str!("sql/0005_tasks.sql"),
    include_str!("sql/0006_task_memories.sql"),
    include_str!("sql/0007_task_edits.sql"),
    include_str!("sql/0008_drawer_folders.sql"),
    include_str!("sql/0009_ideas.sql"),
    include_str!("sql/0010_pins_and_questions.sql"),
    include_str!("sql/0011_task_rod.sql"),
    include_str!("sql/0012_task_move_order.sql"),
    include_str!("sql/0013_task_sessions.sql"),
    include_str!("sql/0014_language.sql"),
    include_str!("sql/0015_ways_and_dates.sql"),
    include_str!("sql/0016_owner_tasks.sql"),
    include_str!("sql/0017_areas.sql"),
    include_str!("sql/0018_relocation.sql"),
    include_str!("sql/0019_common_areas.sql"),
    include_str!("sql/0020_map.sql"),
    include_str!("sql/0021_import.sql"),
    include_str!("sql/0022_windows_proof_path.sql"),
    include_str!("sql/0023_agent_personal.sql"),
    include_str!("sql/0024_sync.sql"),
    include_str!("sql/0025_hygiene.sql"),
];

/// The migration that adds the index of the jots; the splitter of the house is applied to it afterwards.
const JOT_INDEX_VERSION: i64 = 4;
/// The migration that adds the index of the tasks; the splitter of the house is applied to it afterwards.
const TASK_INDEX_VERSION: i64 = 6;
/// The migration that gives each state of a memory its index; the splitter of the house is applied to them afterwards.
const MEMORY_INDEX_VERSION: i64 = 25;
/// The migrations that rebuild a table that other tables point to. Each runs with foreign keys off, outside its
/// transaction, and with `legacy_alter_table` on, and checks every foreign key before it commits (the procedure of
/// the SQLite documentation for changing a table). A migration that is not in this list runs in its transaction with
/// the settings of the connection.
const REBUILDING: [i64; 2] = [18, 21];

/// The newest schema version this program knows.
#[must_use]
pub fn latest() -> i64 {
    i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX)
}

/// The schema version stored in the database; 0 for a database with no schema yet.
///
/// # Errors
/// Returns a storage error when the stored version cannot be read.
pub fn stored_version(conn: &Connection) -> Result<i64> {
    let has_meta: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'meta')",
        [],
        |row| row.get(0),
    )?;
    if !has_meta {
        return Ok(0);
    }
    let text: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match text {
        None => Ok(0),
        Some(text) => text
            .parse()
            .map_err(|_| Error::Storage("the stored schema version is not a number".to_owned())),
    }
}

/// Refuses a database that was written by a newer program.
///
/// # Errors
/// Returns `NewerSchema` when `found` is newer than the schema this program knows.
pub fn refuse_newer(found: i64) -> Result<()> {
    if found > latest() {
        return Err(Error::NewerSchema {
            found,
            supported: latest(),
        });
    }
    Ok(())
}

/// Brings the schema up to the newest version, one migration per transaction.
///
/// # Errors
/// Returns an error when a migration fails; the failed migration leaves no trace.
pub fn upgrade(conn: &mut Connection) -> Result<()> {
    upgrade_marked(conn, &REBUILDING)
}

/// Brings the schema up to the newest version; the migrations in `rebuilding` run as rebuilds of a table.
fn upgrade_marked(conn: &mut Connection, rebuilding: &[i64]) -> Result<()> {
    for (index, sql) in MIGRATIONS.iter().enumerate() {
        let version = i64::try_from(index.saturating_add(1)).unwrap_or(i64::MAX);
        if rebuilding.contains(&version) {
            if stored_version(conn)? < version {
                rebuild(conn, version, sql)?;
            }
        } else {
            apply(conn, version, sql, false)?;
        }
    }
    Ok(())
}

/// Runs a migration that rebuilds a table: foreign keys off and `legacy_alter_table` on while it runs, and both put
/// back as they were afterwards, whether it passed or not.
fn rebuild(conn: &mut Connection, version: i64, sql: &str) -> Result<()> {
    let keys: bool = conn.pragma_query_value(None, "foreign_keys", |row| row.get(0))?;
    conn.pragma_update(None, "foreign_keys", false)?;
    conn.pragma_update(None, "legacy_alter_table", true)?;
    let done = apply(conn, version, sql, true);
    let legacy = conn.pragma_update(None, "legacy_alter_table", false);
    let restored = conn.pragma_update(None, "foreign_keys", keys);
    done?;
    legacy?;
    restored?;
    Ok(())
}

/// Runs one migration in a transaction that takes the write turn first. When `check_keys` is set, no foreign key may
/// be broken when the migration ends: if one is, nothing is kept.
fn apply(conn: &mut Connection, version: i64, sql: &str, check_keys: bool) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if stored_version(&tx)? >= version {
        return Ok(());
    }
    tx.execute_batch(sql)?;
    if version == JOT_INDEX_VERSION {
        tokenizer::align_jot_index(&tx)?;
    }
    if version == TASK_INDEX_VERSION {
        tokenizer::align_task_index(&tx)?;
    }
    if version == MEMORY_INDEX_VERSION {
        tokenizer::align_memory_index(&tx)?;
    }
    if check_keys {
        let broken: Option<String> = tx
            .query_row(
                "SELECT \"table\" FROM pragma_foreign_key_check LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(table) = broken {
            return Err(Error::Storage(format!(
                "migration {version} would break a foreign key of the table {table}; nothing was changed"
            )));
        }
    }
    tx.execute(
        "INSERT INTO meta (key, value) VALUES ('schema_version', ?1) \
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [version.to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_database_has_version_zero_and_upgrades_to_the_latest() {
        let mut conn = Connection::open_in_memory().expect("memory database");
        assert_eq!(stored_version(&conn).ok(), Some(0));
        assert!(upgrade(&mut conn).is_ok());
        assert_eq!(stored_version(&conn).ok(), Some(latest()));
        assert!(upgrade(&mut conn).is_ok());
        assert_eq!(stored_version(&conn).ok(), Some(latest()));
    }

    /// A house at schema 17 with two tasks, made by running the migrations as they were.
    fn house_at_17() -> Connection {
        let conn = Connection::open_in_memory().expect("memory database");
        conn.pragma_update(None, "foreign_keys", true)
            .expect("keys on");
        for sql in MIGRATIONS.iter().take(17) {
            conn.execute_batch(sql).expect("old migration");
        }
        conn.execute_batch(
            "INSERT INTO meta (key, value) VALUES ('house_id', '0123456789abcdef0123456789abcdef'), ('schema_version', '17');
             INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.');
             INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0);
             INSERT INTO task (id, drawer, title, why, created_by)
             VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana');",
        )
        .expect("old rows");
        conn
    }

    fn setting(conn: &Connection, name: &str) -> i64 {
        conn.pragma_query_value(None, name, |row| row.get(0))
            .expect("pragma")
    }

    fn triggers_named(conn: &Connection, name: &str) -> i64 {
        conn.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'trigger' AND name = ?1",
            [name],
            |row| row.get(0),
        )
        .expect("count")
    }

    // the migration that rebuilds task runs with foreign keys off and the old rename, and gives both settings back.
    #[test]
    fn a_marked_migration_rebuilds_with_keys_off_and_gives_the_settings_back() {
        let mut conn = house_at_17();
        assert_eq!(triggers_named(&conn, "task_id_has_a_form"), 0);
        upgrade_marked(&mut conn, &REBUILDING).expect("upgrade");
        assert_eq!(stored_version(&conn).ok(), Some(latest()));
        assert_eq!(setting(&conn, "foreign_keys"), 1);
        assert_eq!(setting(&conn, "legacy_alter_table"), 0);
        assert_eq!(triggers_named(&conn, "task_id_has_a_form"), 1);
        let kept: i64 = conn
            .query_row("SELECT count(*) FROM task", [], |row| row.get(0))
            .expect("count");
        assert_eq!(kept, 2);
    }

    // without its mark the migration cannot rebuild: it fails and leaves the house as it was.
    #[test]
    fn the_rebuild_without_its_mark_fails_and_leaves_nothing() {
        let mut conn = house_at_17();
        let failure = upgrade_marked(&mut conn, &[]).expect_err("must fail");
        assert!(failure.to_string().contains("FOREIGN KEY"), "{failure}");
        assert_eq!(stored_version(&conn).ok(), Some(17));
        assert_eq!(triggers_named(&conn, "task_id_has_a_form"), 0);
        assert_eq!(triggers_named(&conn, "task_known_drawer"), 1);
        let kept: i64 = conn
            .query_row("SELECT count(*) FROM task", [], |row| row.get(0))
            .expect("count");
        assert_eq!(kept, 2);
    }

    // a foreign key that is broken when the rebuild ends stops the migration and keeps nothing.
    #[test]
    fn a_broken_foreign_key_stops_the_rebuild_and_leaves_nothing() {
        let mut conn = house_at_17();
        conn.pragma_update(None, "foreign_keys", false)
            .expect("keys off");
        conn.execute_batch(
            "DROP TRIGGER task_known_parent;
             INSERT INTO task (id, drawer, title, why, created_by, parent)
             VALUES ('home-cccc', 'home', 'Lay the path', 'Mud', 'ana', 'home-zzzz');",
        )
        .expect("a dangling row");
        conn.pragma_update(None, "foreign_keys", true)
            .expect("keys on");
        let failure = upgrade_marked(&mut conn, &REBUILDING).expect_err("must fail");
        assert!(failure.to_string().contains("foreign key"), "{failure}");
        assert_eq!(stored_version(&conn).ok(), Some(17));
        assert_eq!(setting(&conn, "foreign_keys"), 1);
        assert_eq!(setting(&conn, "legacy_alter_table"), 0);
        assert_eq!(triggers_named(&conn, "task_id_has_a_form"), 0);
        let kept: i64 = conn
            .query_row("SELECT count(*) FROM task", [], |row| row.get(0))
            .expect("count");
        assert_eq!(kept, 3);
    }

    // a house at schema 24 with memories in the three states gets an index for each one, with its own splitter, and what
    // was saved and what happened stay as they were.
    #[test]
    fn a_house_at_24_gets_an_index_for_each_state_with_its_splitter() {
        for (splitter, option) in [
            ("unicode61", "unicode61 remove_diacritics 2"),
            ("trigram", "trigram remove_diacritics 1"),
        ] {
            let mut conn = house_at_17();
            for (index, sql) in MIGRATIONS.iter().enumerate().take(24).skip(17) {
                let version = i64::try_from(index + 1).expect("version");
                if REBUILDING.contains(&version) {
                    rebuild(&mut conn, version, sql).expect("rebuild");
                } else {
                    apply(&mut conn, version, sql, false).expect("migration");
                }
            }
            conn.execute_batch(&format!(
                "DROP TABLE memory_fts;
                 CREATE VIRTUAL TABLE memory_fts USING fts5(title, body, content = 'memory', content_rowid = 'id', tokenize = '{option}');
                 UPDATE meta SET value = '{splitter}' WHERE key = 'search_tokenizer';
                 INSERT INTO memory (drawer, kind, title, body, owner) VALUES
                 ('home', 'lesson', 'Old lantern', 'x', 'ana'), ('home', 'lesson', 'New lantern', 'x', 'ana'), ('home', 'lesson', 'Cold lantern', 'x', 'ana');
                 INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'why');
                 DROP TRIGGER memory_keep;
                 UPDATE memory SET state = 'archived' WHERE id = 3;
                 CREATE TRIGGER memory_keep BEFORE UPDATE ON memory BEGIN SELECT RAISE(ABORT, 'no'); END;"
            ))
            .expect("rows at 24");
            let told = "SELECT group_concat(concat_ws('|', id, at, action, memory, detail), ';') FROM event";
            let read = |conn: &Connection, sql: &str| -> String {
                conn.query_row(sql, [], |row| row.get(0)).expect("read")
            };
            let before = read(&conn, told);
            upgrade(&mut conn).expect("upgrade");
            assert_eq!(stored_version(&conn).ok(), Some(25));
            assert_eq!(read(&conn, told), before);
            assert_eq!(crate::memory_index::check(&conn), "ok");
            for (table, number) in [
                ("memory_superseded_fts", 1),
                ("memory_fts", 2),
                ("memory_archived_fts", 3),
            ] {
                let found: i64 = conn
                    .query_row(
                        &format!("SELECT rowid FROM {table} WHERE {table} MATCH 'lantern'"),
                        [],
                        |row| row.get(0),
                    )
                    .expect("one row");
                assert_eq!(found, number, "{splitter} {table}");
                let sql = read(
                    &conn,
                    &format!("SELECT sql FROM sqlite_schema WHERE name = '{table}'"),
                );
                assert!(sql.contains(option), "{sql}");
            }
        }
    }
    #[test]
    fn a_newer_version_is_refused() {
        assert!(refuse_newer(latest()).is_ok());
        assert!(matches!(
            refuse_newer(latest().saturating_add(1)),
            Err(Error::NewerSchema { .. })
        ));
    }
}
