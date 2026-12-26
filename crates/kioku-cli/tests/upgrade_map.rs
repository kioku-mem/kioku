//! A house at schema 19, with memories, a replacement, a link, tasks, notes and all
//! their events, is upgraded when the program opens it so that it has the map: the five tables are born empty, the version
//! of the rule of the plain form is in `meta`, and everything the house had stays exactly as it was.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use rusqlite::Connection;
use rusqlite::types::ValueRef;

const NEW_TABLES: [&str; 5] = ["thing", "thing_alias", "cable", "mention", "thing_move"];

fn house_at_19(sandbox: &Sandbox) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    for sql in [
        include_str!("../../kioku-core/src/sql/0001_base.sql"),
        include_str!("../../kioku-core/src/sql/0002_search.sql"),
        include_str!("../../kioku-core/src/sql/0003_supersede.sql"),
        include_str!("../../kioku-core/src/sql/0004_jots.sql"),
        include_str!("../../kioku-core/src/sql/0005_tasks.sql"),
        include_str!("../../kioku-core/src/sql/0006_task_memories.sql"),
        include_str!("../../kioku-core/src/sql/0007_task_edits.sql"),
        include_str!("../../kioku-core/src/sql/0008_drawer_folders.sql"),
        include_str!("../../kioku-core/src/sql/0009_ideas.sql"),
        include_str!("../../kioku-core/src/sql/0010_pins_and_questions.sql"),
        include_str!("../../kioku-core/src/sql/0011_task_rod.sql"),
        include_str!("../../kioku-core/src/sql/0012_task_move_order.sql"),
        include_str!("../../kioku-core/src/sql/0013_task_sessions.sql"),
        include_str!("../../kioku-core/src/sql/0014_language.sql"),
        include_str!("../../kioku-core/src/sql/0015_ways_and_dates.sql"),
        include_str!("../../kioku-core/src/sql/0016_owner_tasks.sql"),
        include_str!("../../kioku-core/src/sql/0017_areas.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    // the migration that rebuilds task and event runs the way the program runs it: legacy_alter_table on.
    old.pragma_update(None, "legacy_alter_table", true)?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0018_relocation.sql"))?;
    old.pragma_update(None, "legacy_alter_table", false)?;
    old.execute_batch(include_str!(
        "../../kioku-core/src/sql/0019_common_areas.sql"
    ))?;
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '19');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL), ('shop', 'Shop', 'repo', 'shop');
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('shop', 'lesson', 'Opening hours', 'The shop opens at nine.', 'ana'), ('shop', 'lesson', 'Opening hours again', 'The shop opens at eight.', 'ana'), ('home', 'knowledge', 'The till', 'The till is by the door.', 'pat');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'The hours changed');
         INSERT INTO link (a, b, agent) VALUES (2, 3, 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('shop', 'wil', 'A jot before the map');
         INSERT INTO task (id, drawer, title, why, created_by, area, name) VALUES ('shop-aaaa', 'shop', 'Everything about the shop', 'Clients', 'ana', 1, 'Shop');
         INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('shop-bbbb', 'shop', 'shop-aaaa', 'Count the till', 'Money', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('shop-bbbb', 'ana', 'take');
         INSERT INTO common_area (area, drawer, agent) VALUES ('shop-aaaa', 'home', 'pat');",
    )?;
    Ok(())
}

/// Every row of the tables of the house, one text per table, in the order the database reads them.
fn dump(conn: &Connection, tables: &[String]) -> Result<String, Box<dyn std::error::Error>> {
    let mut all = String::new();
    for table in tables {
        let query = if table == "sqlite_sequence" {
            "SELECT * FROM \"sqlite_sequence\" ORDER BY name".to_owned()
        } else {
            format!("SELECT * FROM \"{table}\"")
        };
        let mut statement = conn.prepare(&query)?;
        let columns = statement.column_count();
        let mut rows = statement.query([])?;
        all.push_str(&["[", table, "]\n"].concat());
        while let Some(row) = rows.next()? {
            for index in 0..columns {
                let cell = match row.get_ref(index)? {
                    ValueRef::Null => "null".to_owned(),
                    ValueRef::Integer(n) => n.to_string(),
                    ValueRef::Real(x) => x.to_string(),
                    ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned(),
                    ValueRef::Blob(bytes) => format!("blob{}", bytes.len()),
                };
                all.push_str(&cell);
                all.push('|');
            }
            all.push('\n');
        }
    }
    Ok(all)
}

/// The tables the house had, except `meta`, whose two versions change by design, and the ones of the index of the memories,
/// which is made again with one index for each state.
fn old_tables(conn: &Connection) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut statement =
        conn.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(names
        .into_iter()
        .filter(|name| {
            name != "meta"
                && !name.starts_with("sync_")
                && !name.starts_with("memory_")
                && !NEW_TABLES.contains(&name.as_str())
        })
        .collect())
}

/// The kind, name, table and text of every object of the schema except those of the new tables, in order of name.
fn objects(conn: &Connection) -> Result<String, Box<dyn std::error::Error>> {
    let found: String = conn.query_row(
        "SELECT group_concat(type || '|' || name || '|' || tbl_name || '|' || coalesce(sql, '-'), char(10))
         FROM (SELECT * FROM sqlite_schema
               WHERE tbl_name NOT IN ('memory', 'thing', 'thing_alias', 'cable', 'mention', 'thing_move')
                 AND name NOT IN ('task_step_close_needs_a_proof', 'agent_keep', 'agent_worker_not_personal_update', 'agent_owner_always_personal', 'task_closed_archives')
                 AND tbl_name NOT LIKE 'sync_%' AND name NOT LIKE 'node_id_%' AND name NOT LIKE 'memory_%' ORDER BY name)",
        [],
        |row| row.get(0),
    )?;
    Ok(found)
}

fn meta_but_the_versions(conn: &Connection) -> Result<String, Box<dyn std::error::Error>> {
    let found: String = conn.query_row(
        "SELECT group_concat(key || '=' || value, ';') FROM (SELECT * FROM meta WHERE key NOT IN ('schema_version', 'plain_version', 'node_id') ORDER BY key)",
        [],
        |row| row.get(0),
    )?;
    Ok(found)
}

fn one(conn: &Connection, sql: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(conn.query_row(sql, [], |row| row.get(0))?)
}

// the five tables of the map are born empty, `meta` says the version of the plain form rule, and every table, row, object
// and meta key that the house had stays as it was; opening it again changes nothing.
#[test]
fn a_house_at_schema_19_gets_the_map_empty_and_keeps_everything() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_at_19(&sandbox)?;
    let old = sandbox.raw()?;
    let tables = old_tables(&old)?;
    let (rows, objects_before, meta) = (
        dump(&old, &tables)?,
        objects(&old)?,
        meta_but_the_versions(&old)?,
    );
    drop(old);
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert_eq!(doctor.code, 0, "{doctor:?}");
    assert!(doctor.stdout.contains("schema_version 25\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    assert_eq!(dump(&raw, &tables)?, rows, "a row of the old house changed");
    assert_eq!(
        objects(&raw)?,
        objects_before,
        "an object of the old house changed"
    );
    assert_eq!(meta_but_the_versions(&raw)?, meta);
    assert_eq!(
        one(&raw, "SELECT value FROM meta WHERE key = 'plain_version'")?,
        "1"
    );
    assert_eq!(
        one(&raw, "SELECT value FROM meta WHERE key = 'schema_version'")?,
        "25"
    );
    for table in NEW_TABLES {
        let found = one(
            &raw,
            &format!("SELECT CAST(count(*) AS TEXT) FROM \"{table}\""),
        )?;
        assert_eq!(found, "0", "{table}");
        let strict = one(
            &raw,
            &format!(
                "SELECT CAST(count(*) AS TEXT) FROM sqlite_schema WHERE type = 'table' AND name = '{table}' AND sql LIKE '%STRICT%'"
            ),
        )?;
        assert_eq!(strict, "1", "{table} is strict");
    }
    assert_eq!(one(&raw, "PRAGMA integrity_check")?, "ok");
    assert_eq!(
        one(
            &raw,
            "SELECT CAST(count(*) AS TEXT) FROM pragma_foreign_key_check"
        )?,
        "0"
    );
    let all_tables: Vec<String> = old_tables(&raw)?
        .into_iter()
        .chain(NEW_TABLES.map(str::to_owned))
        .collect();
    let first = dump(&raw, &all_tables)?;
    drop(raw);
    let again = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert_eq!(again.code, 0, "{again:?}");
    assert_eq!(
        dump(&sandbox.raw()?, &all_tables)?,
        first,
        "opening again changed something"
    );
    Ok(())
}

// the program opens the upgraded house with its commands, as before, and writes nothing in the map by itself.
#[test]
fn the_upgraded_house_works_and_the_commands_leave_the_map_empty() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_at_19(&sandbox)?;
    let shown = sandbox.kioku(&["show", "2"]).agent("ana").run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    assert!(shown.stdout.contains("Opening hours again"), "{shown:?}");
    sandbox.save("ana", "lesson", "Closing hours", "The shop closes at six.")?;
    let raw = sandbox.raw()?;
    for table in NEW_TABLES {
        let found = one(
            &raw,
            &format!("SELECT CAST(count(*) AS TEXT) FROM \"{table}\""),
        )?;
        assert_eq!(found, "0", "{table}");
    }
    assert_eq!(
        one(
            &raw,
            "SELECT CAST(count(*) AS TEXT) FROM event WHERE action = 'saved'"
        )?,
        "4"
    );
    Ok(())
}

// a house that a newer program marked with a schema after this one is not opened and is not written.
#[test]
fn a_house_with_a_newer_schema_than_the_map_is_refused_and_left_as_it_is() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_at_19(&sandbox)?;
    let first = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert_eq!(first.code, 0, "{first:?}");
    sandbox.raw()?.execute(
        "UPDATE meta SET value = '26' WHERE key = 'schema_version'",
        [],
    )?;
    let raw = sandbox.raw()?;
    let tables = old_tables(&raw)?;
    let before = dump(&raw, &tables)?;
    drop(raw);
    let refused = sandbox.kioku(&["show", "2"]).agent("ana").run()?;
    assert_eq!(refused.code, 3, "{refused:?}");
    assert!(refused.stderr.contains("version"), "{refused:?}");
    assert_eq!(dump(&sandbox.raw()?, &tables)?, before);
    Ok(())
}
