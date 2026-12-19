//! Several writers at the same time wait for their turn and lose nothing.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use std::process::{Command, Stdio};

const WRITERS: usize = 8;
const SAVES: usize = 25;

#[test]
fn eight_writers_save_every_memory_and_the_database_stays_healthy() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let mut children = Vec::new();
    for writer in 0..WRITERS {
        let house = sandbox.house();
        let user = sandbox.user_home();
        children.push(std::thread::spawn(move || {
            let mut failed = 0_usize;
            for n in 0..SAVES {
                let mut command = Command::new(env!("CARGO_BIN_EXE_kioku"));
                let status = harness::emptied(&mut command)
                    .args([
                        "save",
                        "--kind",
                        "lesson",
                        &format!("Writer {writer} memory {n}"),
                        &format!(
                            "Body w{writer}n{n}a w{writer}n{n}b w{writer}n{n}c w{writer}n{n}d"
                        ),
                    ])
                    .env(kioku_core::platform::USER_HOME_VAR, &user)
                    .env("KIOKU_HOME", &house)
                    .env("KIOKU_AGENT", "ana")
                    .current_dir(&house)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                if !status.is_ok_and(|s| s.success()) {
                    failed = failed.saturating_add(1);
                }
            }
            failed
        }));
    }
    let mut failed = 0_usize;
    for child in children {
        failed = failed.saturating_add(child.join().map_err(|_| "a writer panicked")?);
    }
    assert_eq!(failed, 0, "{failed} saves failed");
    let raw = rusqlite::Connection::open(sandbox.database())?;
    let total: i64 = raw.query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?;
    assert_eq!(total, i64::try_from(WRITERS * SAVES)?);
    let distinct: i64 = raw.query_row("SELECT count(DISTINCT uid) FROM memory", [], |row| {
        row.get(0)
    })?;
    assert_eq!(distinct, total);
    let events: i64 = raw.query_row("SELECT count(*) FROM event", [], |row| row.get(0))?;
    assert_eq!(events, total);
    let health: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(health, "ok");
    Ok(())
}
