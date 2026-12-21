//! The safety rules for SQLite: settings of every connection, the guards, and the places a database may live.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::{Error, Options, Store, connection, fscheck};
use std::time::Duration;

fn setting(store: &Store, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let found = store.settings()?.into_iter().find(|(key, _)| key == name);
    Ok(found.ok_or("setting not reported")?.1)
}

#[test]
fn every_connection_carries_its_settings() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let store = Store::open(temp.path())?;
    for (name, want) in [
        ("foreign_keys", "on"),
        ("defensive", "on"),
        ("trusted_schema", "off"),
        ("cell_size_check", "on"),
        ("mmap_size", "0"),
        ("journal_mode", "wal"),
        ("synchronous", "full"),
        ("busy_timeout", "10000"),
        ("hard_heap_limit", "134217728"),
        ("schema_version", "24"),
        ("integrity_check", "ok"),
        ("foreign_key_check", "ok"),
    ] {
        assert_eq!(setting(&store, name)?, want, "{name}");
    }
    assert!(setting(&store, "sqlite_version")?.starts_with("3."));
    Ok(())
}

// each limit is read back from the connection.
#[test]
fn the_limits_are_lowered() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let store = Store::open(temp.path())?;
    for (limit, value) in connection::LIMITS {
        assert_eq!(store.connection().limit(limit)?, value, "{limit:?}");
    }
    assert_eq!(setting(&store, "sqlite_limit_attached")?, "0");
    Ok(())
}

// outside the migrations nobody creates or drops anything.
#[test]
fn a_normal_connection_cannot_change_the_structure() -> TestResult {
    let temp = Temp::new()?;
    let store = temp.house()?;
    let conn = store.connection();
    for sql in [
        "CREATE TABLE extra (x TEXT)",
        "CREATE INDEX extra_idx ON memory (title)",
        "CREATE VIEW extra_view AS SELECT 1",
        "CREATE TRIGGER extra_t AFTER INSERT ON memory BEGIN SELECT 1; END",
        "CREATE TEMP TABLE scratch (x TEXT)",
        "DROP TABLE memory",
        "DROP TRIGGER memory_keep",
        "ALTER TABLE memory ADD COLUMN extra TEXT",
        "ATTACH DATABASE ':memory:' AS other",
        "PRAGMA writable_schema = ON",
    ] {
        assert!(conn.execute_batch(sql).is_err(), "accepted: {sql}");
    }
    let tables: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE name = 'memory'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(tables, 1);
    Ok(())
}

// even with the schema open for writing, the schema table stays shut.
#[test]
fn the_defensive_mode_keeps_the_schema_table_shut() -> TestResult {
    let temp = Temp::new()?;
    let store = temp.house()?;
    let result = store
        .connection()
        .execute_batch("UPDATE sqlite_schema SET name = 'x'");
    assert!(result.is_err());
    Ok(())
}

// a statement that runs for too long is cut.
#[test]
fn a_statement_that_never_ends_is_stopped() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let options = Options {
        busy_timeout: Duration::from_secs(1),
        query_timeout: Duration::from_millis(300),
    };
    let store = Store::open_with(temp.path(), options)?;
    let started = std::time::Instant::now();
    let result: Result<i64, _> = store.connection().query_row(
        "WITH RECURSIVE forever (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM forever) SELECT count(*) FROM forever",
        [],
        |row| row.get(0),
    );
    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(5));
    let after: i64 = store
        .connection()
        .query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?;
    assert_eq!(after, 1);
    Ok(())
}

// an old library is refused.
#[test]
fn an_old_sqlite_is_refused() {
    assert!(matches!(
        connection::check_sqlite_version(3_051_002, "3.51.2"),
        Err(Error::OldSqlite { .. })
    ));
    assert!(connection::check_sqlite_version(3_051_003, "3.51.3").is_ok());
}

// a writer waits for its turn instead of failing.
#[test]
fn a_writer_waits_for_the_turn_of_another() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let holder = temp.raw()?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    let path = temp.path().to_path_buf();
    let writer = std::thread::spawn(move || -> Result<(), Error> {
        let mut store = Store::open(&path)?;
        store.save(
            "ana",
            &kioku_core::NewMemory {
                drawer: kioku_core::DrawerChoice::Named("home"),
                kind: kioku_core::Kind::Lesson,
                title: "Waited",
                body: "Body",
                commit: None,
                origin: None,
                task: None,
                allow_alike: false,
            },
        )?;
        Ok(())
    });
    std::thread::sleep(Duration::from_millis(400));
    holder.execute_batch("COMMIT")?;
    writer.join().map_err(|_| "writer panicked")??;
    let total: i64 = temp
        .raw()?
        .query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?;
    assert_eq!(total, 2);
    Ok(())
}

#[test]
fn a_writer_that_waits_too_long_gets_a_clear_busy_error() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let holder = temp.raw()?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    let options = Options {
        busy_timeout: Duration::from_millis(200),
        query_timeout: Duration::from_secs(30),
    };
    let mut store = Store::open_with(temp.path(), options)?;
    let result = store.add_agent("late", kioku_core::AgentKind::Agent, false, &[]);
    assert!(matches!(result, Err(Error::Busy)), "{result:?}");
    Ok(())
}

// a damaged or foreign file is not trusted.
#[test]
fn a_damaged_file_is_refused() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    std::fs::write(temp.database(), vec![7_u8; 8192])?;
    let result = Store::open(temp.path());
    assert!(
        matches!(result, Err(Error::Storage(_))),
        "{:?}",
        result.err()
    );
    Ok(())
}

#[test]
fn a_database_made_by_another_program_is_refused() -> TestResult {
    let temp = Temp::new()?;
    std::fs::create_dir_all(temp.path().join(".kioku"))?;
    rusqlite::Connection::open(temp.database())?.execute_batch("CREATE TABLE other (x TEXT)")?;
    let result = Store::open(temp.path());
    assert!(
        matches!(result, Err(Error::Storage(_))),
        "{:?}",
        result.err()
    );
    Ok(())
}

#[test]
fn a_file_with_a_broken_page_fails_its_health_check() -> TestResult {
    let temp = Temp::new()?;
    let store = temp.house()?;
    for n in 0..300 {
        let mut shared = Store::open(temp.path())?;
        shared.save(
            "ana",
            &kioku_core::NewMemory {
                drawer: kioku_core::DrawerChoice::Named("home"),
                kind: kioku_core::Kind::Lesson,
                title: &format!("Memory {n}"),
                body: &"filler ".repeat(200),
                commit: None,
                origin: None,
                task: None,
                allow_alike: false,
            },
        )?;
    }
    store
        .connection()
        .pragma_update(None, "wal_checkpoint", "TRUNCATE")?;
    drop(store);
    let mut bytes = std::fs::read(temp.database())?;
    let start = bytes.len() / 2;
    for byte in bytes.iter_mut().skip(start).take(4096) {
        *byte = 0xff;
    }
    std::fs::write(temp.database(), bytes)?;
    // the check of the whole file runs when there is no record of one that passed: on Unix the opens left one
    if cfg!(unix) {
        std::fs::remove_file(temp.path().join(".kioku").join("last-check"))?;
    }
    assert!(Store::open(temp.path()).is_err());
    Ok(())
}

// the database is reached by one plain path.
#[cfg(unix)]
#[test]
fn a_linked_database_file_is_refused() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    let hard = temp.path().join("hard-link.db");
    std::fs::hard_link(temp.database(), &hard)?;
    let result = Store::open(temp.path());
    assert!(
        matches!(result, Err(Error::Storage(_))),
        "{:?}",
        result.err()
    );
    std::fs::remove_file(&hard)?;
    assert!(Store::open(temp.path()).is_ok());
    let moved = temp.path().join("real.db");
    std::fs::rename(temp.database(), &moved)?;
    std::os::unix::fs::symlink(&moved, temp.database())?;
    let result = Store::open(temp.path());
    assert!(
        matches!(result, Err(Error::Storage(_))),
        "{:?}",
        result.err()
    );
    Ok(())
}

// network file systems are refused.
#[test]
fn network_file_systems_are_refused() {
    let table =
        "30 24 0:25 / /mnt/share rw - nfs4 server:/share rw\n24 1 8:1 / / rw - ext4 /dev/sda1 rw\n";
    let kind = fscheck::type_in_table(
        table,
        std::path::Path::new("/mnt/share/house/.kioku/kioku.db"),
    );
    assert!(kind.is_some_and(|k| fscheck::NETWORK_TYPES.contains(&k.as_str())));
    let local = fscheck::type_in_table(table, std::path::Path::new("/data/x/db"));
    assert!(local.is_some_and(|k| !fscheck::NETWORK_TYPES.contains(&k.as_str())));
}

#[test]
fn the_house_database_lives_on_a_local_disk() -> TestResult {
    let temp = Temp::new()?;
    drop(temp.house()?);
    if let Some(kind) = fscheck::filesystem_type(&temp.database()) {
        assert!(!fscheck::NETWORK_TYPES.contains(&kind.as_str()), "{kind}");
    }
    Ok(())
}

// the database lives alone in its folder, and the folder holds only its own files.
#[test]
fn the_marker_folder_holds_only_the_database_and_its_companions() -> TestResult {
    let temp = Temp::new()?;
    let store = temp.house()?;
    drop(store);
    for entry in std::fs::read_dir(temp.path().join(".kioku"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        assert!(
            ["kioku.db", "kioku.db-wal", "kioku.db-shm"].contains(&name.as_str()),
            "unexpected file {name}"
        );
    }
    Ok(())
}
