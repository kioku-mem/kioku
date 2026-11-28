//! Reading with a connection that cannot write: the work that `read_only` runs cannot change the database, whatever
//! it tries, and the connection writes again when the work is over.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};

fn memories(temp: &Temp) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(temp
        .raw()?
        .query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?)
}

// a statement that writes fails while the work runs and nothing is written; a statement that reads works; afterwards
// the same connection can write.
#[test]
fn a_write_inside_read_only_work_fails_and_the_connection_writes_again_afterwards() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    let before = memories(&temp)?;
    let seen = store.read_only(|conn| {
        Ok(conn.query_row("SELECT count(*) FROM memory", [], |row| {
            row.get::<_, i64>(0)
        })?)
    })?;
    assert_eq!(seen, before);
    let attempt = store.read_only(|conn| {
        conn.execute(
            "UPDATE meta SET value = 'english' WHERE key = 'language'",
            [],
        )?;
        Ok(())
    });
    assert!(attempt.is_err(), "the write went through");
    let insert = store.read_only(|conn| {
        conn.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 't', 'b', 'ana')",
            [],
        )?;
        Ok(())
    });
    assert!(insert.is_err(), "the insert went through");
    assert_eq!(memories(&temp)?, before);
    assert_eq!(store.language_setting()?, "none", "the setting changed");
    store.connection().execute(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 't', 'b', 'ana')",
        [],
    )?;
    assert_eq!(memories(&temp)?, before.saturating_add(1));
    Ok(())
}
