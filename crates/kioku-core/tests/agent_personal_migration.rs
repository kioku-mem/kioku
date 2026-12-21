//! Migration 0023 and database-level rules for changing `agent.personal`:
//! - `agent_keep` still aborts any update to `name`, `kind`, or `created_at` (and `agent_keep_delete` still aborts deletes).
//! - Database triggers refuse `personal = 1` on a worker and `personal = 0` on the owner.
//! - Upgrading a schema-22 house with agents of all three kinds preserves every row and enforces the new rules.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::{PersonalChange, migrate};
use rusqlite::Connection;

const BEFORE_23: [&str; 22] = [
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
    include_str!("../src/sql/0021_import.sql"),
    include_str!("../src/sql/0022_windows_proof_path.sql"),
];

fn make_house_at_22(temp: &Temp) -> Result<Connection, Box<dyn std::error::Error>> {
    let dir = temp.path().join(".kioku");
    std::fs::create_dir_all(&dir)?;
    let conn = Connection::open(temp.database())?;
    conn.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    for (idx, sql) in BEFORE_23.iter().enumerate() {
        let version = idx.saturating_add(1);
        if version == 18 || version == 21 {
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
            ('schema_version', '22');
         INSERT INTO drawer (id, name, class, path) VALUES
            ('home', 'Home', 'home', '.'),
            ('personal', 'Personal', 'personal', NULL);
         INSERT INTO agent (name, kind, personal) VALUES
            ('pat', 'owner', 1),
            ('ana', 'agent', 0),
            ('kai', 'agent', 1),
            ('wil', 'worker', 0);",
    )?;
    Ok(conn)
}

fn read_agents(conn: &Connection) -> Result<Vec<(String, String, i64, String)>, rusqlite::Error> {
    let mut stmt =
        conn.prepare("SELECT name, kind, personal, created_at FROM agent ORDER BY name")?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[test]
fn migration_23_upgrades_schema_22_preserves_agents_and_enforces_locks() -> TestResult {
    let temp = Temp::new()?;
    let mut conn = make_house_at_22(&temp)?;
    let before = read_agents(&conn)?;
    assert_eq!(before.len(), 4);

    migrate::upgrade(&mut conn)?;
    assert_eq!(migrate::stored_version(&conn)?, 24);

    let integrity: String = conn.pragma_query_value(None, "integrity_check", |r| r.get(0))?;
    assert_eq!(integrity, "ok");
    let fk_errors: i64 =
        conn.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    assert_eq!(fk_errors, 0);

    // A house of before gets the id of its node, which no other one has.
    let node: String = conn.query_row("SELECT value FROM meta WHERE key = 'node_id'", [], |r| {
        r.get(0)
    })?;
    assert_eq!(node.len(), 32);
    assert!(node.bytes().all(|byte| byte.is_ascii_hexdigit()), "{node}");

    // Every agent row (including created_at) survives untouched.
    assert_eq!(read_agents(&conn)?, before);

    // A regular agent's personal flag can be turned on and off.
    conn.execute("UPDATE agent SET personal = 1 WHERE name = 'ana'", [])?;
    let ana_on: i64 = conn.query_row("SELECT personal FROM agent WHERE name = 'ana'", [], |r| {
        r.get(0)
    })?;
    assert_eq!(ana_on, 1);
    conn.execute("UPDATE agent SET personal = 0 WHERE name = 'ana'", [])?;
    let ana_off: i64 =
        conn.query_row("SELECT personal FROM agent WHERE name = 'ana'", [], |r| {
            r.get(0)
        })?;
    assert_eq!(ana_off, 0);

    // Forbidden UPDATEs on name, kind, created_at still abort (even when combined with personal).
    for sql in [
        "UPDATE agent SET name = 'ana2' WHERE name = 'ana'",
        "UPDATE agent SET kind = 'owner' WHERE name = 'ana'",
        "UPDATE agent SET kind = 'agent' WHERE name = 'wil'",
        "UPDATE agent SET created_at = '2020-01-01T00:00:00.000Z' WHERE name = 'ana'",
        "UPDATE agent SET name = 'ana', personal = 1 WHERE name = 'ana'",
        "UPDATE agent SET kind = 'agent', personal = 1 WHERE name = 'ana'",
        "UPDATE agent SET created_at = created_at, personal = 1 WHERE name = 'ana'",
    ] {
        let err = conn
            .execute(sql, [])
            .expect_err("forbidden agent update must abort");
        assert!(
            err.to_string().contains("an agent cannot be changed"),
            "{sql}: {err}"
        );
    }

    // Worker cannot get personal = 1 at the database level.
    let worker_err = conn
        .execute("UPDATE agent SET personal = 1 WHERE name = 'wil'", [])
        .expect_err("worker personal=1 must abort");
    assert!(
        worker_err
            .to_string()
            .contains("a worker cannot be allowed in the personal drawer"),
        "{worker_err}"
    );

    // Owner cannot get personal = 0 at the database level.
    let owner_err = conn
        .execute("UPDATE agent SET personal = 0 WHERE name = 'pat'", [])
        .expect_err("owner personal=0 must abort");
    assert!(
        owner_err
            .to_string()
            .contains("the owner is always allowed in the personal drawer"),
        "{owner_err}"
    );

    // DELETE on agent is still aborted by agent_keep_delete.
    let del_err = conn
        .execute("DELETE FROM agent WHERE name = 'ana'", [])
        .expect_err("delete agent must abort");
    assert!(
        del_err.to_string().contains("an agent cannot be deleted"),
        "{del_err}"
    );

    // Every agent row still matches the initial state.
    assert_eq!(read_agents(&conn)?, before);
    Ok(())
}

#[test]
fn store_set_agent_personal_toggles_and_refuses_invalid_cases() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.add_agent("wil", kioku_core::AgentKind::Worker, false, &[])?;

    assert_eq!(
        store.set_agent_personal("ana", true)?,
        PersonalChange::Changed
    );
    assert!(store.agent("ana")?.personal);
    assert_eq!(
        store.set_agent_personal("ana", true)?,
        PersonalChange::Already
    );

    assert_eq!(
        store.set_agent_personal("ana", false)?,
        PersonalChange::Changed
    );
    assert!(!store.agent("ana")?.personal);
    assert_eq!(
        store.set_agent_personal("ana", false)?,
        PersonalChange::Already
    );

    // Owner allow is already; owner revoke is refused.
    assert_eq!(
        store.set_agent_personal("pat", true)?,
        PersonalChange::Already
    );
    let owner_revoke = store
        .set_agent_personal("pat", false)
        .expect_err("owner revoke must fail");
    assert!(
        owner_revoke
            .to_string()
            .contains("the owner is always allowed in the personal drawer"),
        "{owner_revoke}"
    );

    // Worker allow is refused with the exact add_agent message.
    let worker_allow = store
        .set_agent_personal("wil", true)
        .expect_err("worker allow must fail");
    assert!(
        worker_allow
            .to_string()
            .contains("a worker cannot be allowed in the personal drawer"),
        "{worker_allow}"
    );

    // Unknown agent names kioku admin agent list.
    let missing = store
        .set_agent_personal("ghost", true)
        .expect_err("missing agent must fail");
    assert!(
        missing.to_string().contains("ghost")
            && missing.to_string().contains("kioku admin agent list"),
        "{missing}"
    );
    Ok(())
}
