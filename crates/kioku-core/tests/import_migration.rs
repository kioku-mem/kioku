//! Migration 0021 and database-level rules for imported memories.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::{DrawerChoice, Kind, NewMemory, Store, migrate};
use rusqlite::Connection;

const BEFORE_21: [&str; 20] = [
    include_str!("../src/sql/0001_base.sql"),
    include_str!("../src/sql/0002_search.sql"),
    include_str!("../src/sql/0003_supersede.sql"),
    include_str!("../src/sql/0004_jots.sql"),
    include_str!("../src/sql/0005_tasks.sql"),
    include_str!("../src/sql/0006_task_memories.sql"),
    include_str!("../src/sql/0007_task_edits.sql"),
    include_str!("../src/sql/0008_drawer_folders.sql"),
    include_str!("../src/sql/0009_ideas.sql"),
    include_str!("../src/sql/0010_pins_and_questions.sql"),
    include_str!("../src/sql/0011_task_rod.sql"),
    include_str!("../src/sql/0012_task_move_order.sql"),
    include_str!("../src/sql/0013_task_sessions.sql"),
    include_str!("../src/sql/0014_language.sql"),
    include_str!("../src/sql/0015_ways_and_dates.sql"),
    include_str!("../src/sql/0016_owner_tasks.sql"),
    include_str!("../src/sql/0017_areas.sql"),
    include_str!("../src/sql/0018_relocation.sql"),
    include_str!("../src/sql/0019_common_areas.sql"),
    include_str!("../src/sql/0020_map.sql"),
];

fn make_house_at_20(temp: &Temp) -> Result<Connection, Box<dyn std::error::Error>> {
    let dir = temp.path().join(".kioku");
    std::fs::create_dir_all(&dir)?;
    let conn = Connection::open(temp.database())?;
    conn.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    for (idx, sql) in BEFORE_21.iter().enumerate() {
        let version = idx.saturating_add(1);
        if version == 18 {
            conn.pragma_update(None, "foreign_keys", false)?;
            conn.pragma_update(None, "legacy_alter_table", true)?;
            conn.execute_batch(sql)?;
            conn.pragma_update(None, "legacy_alter_table", false)?;
            conn.pragma_update(None, "foreign_keys", true)?;
        } else {
            conn.execute_batch(sql)?;
        }
    }
    conn.execute_batch(
        "INSERT OR REPLACE INTO meta (key, value) VALUES
            ('house_id', '0123456789abcdef0123456789abcdef'),
            ('schema_version', '20');
         INSERT INTO drawer (id, name, class, path) VALUES
            ('home', 'Home', 'home', '.'),
            ('personal', 'Personal', 'personal', NULL);
         INSERT INTO agent (name, kind, personal) VALUES
            ('pat', 'owner', 1),
            ('ana', 'agent', 0);
         INSERT INTO memory (drawer, kind, title, body, owner, origin, via)
         VALUES ('home', 'knowledge', 'Old engram 42', 'First copy from engram', 'ana', 'engram:42', 'cli');
         INSERT INTO memory (drawer, kind, title, body, owner, origin, via)
         VALUES ('home', 'knowledge', 'Replacement of 42', 'Updated fact', 'ana', NULL, 'cli');
         INSERT INTO supersession (old, new, reason, agent)
         VALUES (1, 2, 'fixed typo', 'ana');
         INSERT INTO memory (drawer, kind, title, body, owner, origin, via)
         VALUES ('home', 'knowledge', 'Current engram 42', 'Second live copy with same origin', 'ana', 'engram:42', 'cli');",
    )?;
    Ok(conn)
}

/// The triggers of the memories that the migration of the indexes by state makes, or makes again.
const REMADE_LATER: [&str; 4] = [
    "memory_index",
    "memory_index_state",
    "memory_saved_event",
    "memory_keep",
];

fn memory_objects(conn: &Connection, kind: &str) -> Result<Vec<String>, rusqlite::Error> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_schema
         WHERE tbl_name = 'memory' AND type = ?1 AND name NOT LIKE 'sqlite_%'
         ORDER BY rowid",
    )?;
    let names = stmt
        .query_map([kind], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(names)
}

/// Every old trigger survives, and the ones that no later migration makes again keep their order.
fn assert_triggers_kept(before: Vec<String>, after: Vec<String>) {
    for name in &before {
        assert!(after.contains(name), "missing trigger {name}");
    }
    let untouched = |all: Vec<String>| -> Vec<String> {
        all.into_iter()
            .filter(|name| !REMADE_LATER.contains(&name.as_str()))
            .collect()
    };
    assert_eq!(untouched(after), untouched(before));
}

#[test]
fn migration_21_keeps_duplicate_engram_origins_and_all_triggers_and_indexes() -> TestResult {
    let temp = Temp::new()?;
    let mut conn = make_house_at_20(&temp)?;

    let triggers_before = memory_objects(&conn, "trigger")?;
    let indexes_before = memory_objects(&conn, "index")?;
    assert_eq!(triggers_before.len(), 15, "{triggers_before:?}");
    assert_eq!(indexes_before.len(), 5, "{indexes_before:?}");

    migrate::upgrade(&mut conn)?;
    assert_eq!(migrate::stored_version(&conn)?, 25);

    let fk: i64 = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
    let legacy: i64 = conn.pragma_query_value(None, "legacy_alter_table", |r| r.get(0))?;
    assert_eq!(fk, 1);
    assert_eq!(legacy, 0);

    let integrity: String = conn.pragma_query_value(None, "integrity_check", |r| r.get(0))?;
    assert_eq!(integrity, "ok");
    let fk_errors: i64 =
        conn.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    assert_eq!(fk_errors, 0);

    assert_triggers_kept(triggers_before, memory_objects(&conn, "trigger")?);

    // Every old index survives, plus memory_imported_once.
    let indexes_after = memory_objects(&conn, "index")?;
    assert_eq!(indexes_after.len(), indexes_before.len().saturating_add(1));
    for name in &indexes_before {
        assert!(indexes_after.contains(name), "missing index {name}");
    }
    assert!(
        indexes_after.contains(&"memory_imported_once".to_owned()),
        "missing memory_imported_once in {indexes_after:?}"
    );

    // Both engram:42 rows survive (one superseded, one current).
    let mut stmt = conn.prepare(
        "SELECT id, state, origin, via FROM memory WHERE origin = 'engram:42' ORDER BY id",
    )?;
    let rows: Vec<(i64, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        rows,
        vec![
            (
                1,
                "superseded".to_owned(),
                "engram:42".to_owned(),
                "cli".to_owned()
            ),
            (
                3,
                "current".to_owned(),
                "engram:42".to_owned(),
                "cli".to_owned()
            ),
        ]
    );
    drop(stmt);
    drop(conn);

    // Opening with Store works, AUTOINCREMENT advances from 3 -> 4, and save --origin behaves as before.
    let mut store = Store::open(temp.path())?;
    let dup = store.save(
        "ana",
        &NewMemory {
            drawer: DrawerChoice::Named("home"),
            kind: Kind::Knowledge,
            title: "Another engram 42",
            body: "Should be refused because #3 is current",
            commit: None,
            origin: Some("engram:42"),
            task: None,
            allow_alike: true,
        },
    );
    assert!(dup.is_err(), "save with live engram:42 must still fail");

    let saved = store.save(
        "ana",
        &NewMemory {
            drawer: DrawerChoice::Named("home"),
            kind: Kind::Knowledge,
            title: "Engram 99",
            body: "Brand new engram origin via save",
            commit: None,
            origin: Some("engram:99"),
            task: None,
            allow_alike: true,
        },
    )?;
    assert_eq!(saved.id, 4);

    // Non-engram origin is still refused by save.
    let non_engram = store.save(
        "ana",
        &NewMemory {
            drawer: DrawerChoice::Named("home"),
            kind: Kind::Knowledge,
            title: "Other source",
            body: "Save should not accept claude-mem origins",
            commit: None,
            origin: Some("claude-mem:obs-1"),
            task: None,
            allow_alike: true,
        },
    );
    assert!(non_engram.is_err());

    Ok(())
}

#[test]
fn database_rules_allow_past_dates_only_for_import_with_valid_origin() -> TestResult {
    let temp = Temp::new()?;
    let _store = temp.house()?;
    let conn = temp.raw()?;

    // cli and mcp still refuse backdated created_at.
    for via in ["cli", "mcp"] {
        let err = conn
            .execute(
                "INSERT INTO memory (drawer, kind, title, body, owner, created_at, via)
                 VALUES ('home', 'knowledge', 'Backdated', 'Should fail', 'ana', '2024-01-10T10:00:00.000Z', ?1)",
                [via],
            )
            .expect_err("cli/mcp backdating must fail");
        assert!(
            err.to_string()
                .contains("the date of a memory is set by the database"),
            "{err}"
        );
    }

    // import without origin is refused.
    assert!(
        conn.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, created_at, via)
             VALUES ('home', 'knowledge', 'No origin', 'Should fail', 'ana', '2024-01-10T10:00:00.000Z', 'import')",
            [],
        )
        .is_err()
    );

    // import with future date is refused.
    assert!(
        conn.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, created_at, origin, via)
             VALUES ('home', 'knowledge', 'Future', 'Should fail', 'ana', '2099-01-10T10:00:00.000Z', 'engram:5', 'import')",
            [],
        )
        .is_err()
    );

    // import with adopted: origin or bad source name is refused.
    for bad in [
        "adopted:ana#1",
        "BadSource:1",
        ":1",
        "src:",
        "engram:bad id",
        "-bad:1",
    ] {
        assert!(
            conn.execute(
                "INSERT INTO memory (drawer, kind, title, body, owner, created_at, origin, via)
                 VALUES ('home', 'knowledge', 'Bad origin', 'Should fail', 'ana', '2024-01-10T10:00:00.000Z', ?1, 'import')",
                [bad],
            )
            .is_err(),
            "accepted bad origin {bad:?}"
        );
    }

    // import with valid past date and general <source>:<id> succeeds.
    conn.execute(
        "INSERT INTO memory (drawer, kind, title, body, owner, created_at, origin, via)
         VALUES ('home', 'decision', 'Historical choice', 'We chose Postgres', 'ana', '2024-06-15T10:30:00.000Z', 'claude-mem:obs-42', 'import')",
        [],
    )?;
    let imported_id = conn.last_insert_rowid();

    // Even after superseding an imported memory, memory_imported_once refuses a duplicate (owner, origin).
    conn.execute(
        "INSERT INTO memory (drawer, kind, title, body, owner, via)
         VALUES ('home', 'decision', 'Newer choice', 'We chose SQLite', 'ana', 'cli')",
        [],
    )?;
    let newer_id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO supersession (old, new, reason, agent) VALUES (?1, ?2, 'changed db', 'ana')",
        (imported_id, newer_id),
    )?;

    assert!(
        conn.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, created_at, origin, via)
             VALUES ('home', 'decision', 'Duplicate import', 'Should be blocked', 'ana', '2024-06-15T10:30:00.000Z', 'claude-mem:obs-42', 'import')",
            [],
        )
        .is_err(),
        "memory_imported_once must block re-importing a superseded imported memory"
    );

    assert!(
        conn.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, created_at, origin, via)
             VALUES ('home', 'decision', 'Duplicate by another agent', 'Should be blocked house-wide', 'pat', '2024-06-15T10:30:00.000Z', 'claude-mem:obs-42', 'import')",
            [],
        )
        .is_err(),
        "memory_imported_once must block another agent from importing the same origin"
    );

    Ok(())
}

#[test]
fn migration_21_does_not_regress_memory_sequence_when_seq_exceeds_max_id() -> TestResult {
    let temp = Temp::new()?;
    let conn = make_house_at_20(&temp)?;
    conn.execute(
        "UPDATE sqlite_sequence SET seq = 500 WHERE name = 'memory'",
        [],
    )?;
    drop(conn);

    // Opening with Store runs migration 21 under the real production connection settings.
    let mut store = Store::open(temp.path())?;
    let saved = store.save(
        "ana",
        &NewMemory {
            drawer: DrawerChoice::Named("home"),
            kind: Kind::Knowledge,
            title: "After sequence 500",
            body: "The next memory id must not regress after rebuilding the memory table.",
            commit: None,
            origin: None,
            task: None,
            allow_alike: true,
        },
    )?;
    assert_eq!(saved.id, 501);
    Ok(())
}

#[test]
fn readonly_plan_import_works_on_schema_20_without_upgrading_or_writing_files() -> TestResult {
    let temp = Temp::new()?;
    let conn = make_house_at_20(&temp)?;
    drop(conn);
    let db_before = std::fs::read(temp.database())?;
    let last_check = temp.path().join(".kioku").join("last-check");

    let store = Store::open_readonly(temp.path())?;
    let items = vec![
        kioku_core::ImportItem {
            origin: "engram:42".to_owned(),
            kind: Kind::Knowledge,
            title: "Already there".to_owned(),
            body: "Matches pre-21 engram:42".to_owned(),
            created_at: Some("2025-01-01".to_owned()),
            project: None,
            source_line: None,
        },
        kioku_core::ImportItem {
            origin: "engram:500".to_owned(),
            kind: Kind::Decision,
            title: "New import".to_owned(),
            body: "Not yet in house".to_owned(),
            created_at: Some("2025-01-02".to_owned()),
            project: None,
            source_line: None,
        },
    ];
    let plan = store.plan_import("ana", &items, &kioku_core::ImportOptions::default())?;
    assert_eq!(plan.already_present, 1);
    assert_eq!(plan.to_import, 1);
    drop(store);

    assert!(!last_check.exists());
    let conn = Connection::open(temp.database())?;
    assert_eq!(migrate::stored_version(&conn)?, 20);
    drop(conn);
    assert_eq!(std::fs::read(temp.database())?, db_before);
    Ok(())
}
