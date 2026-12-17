//! The check of the whole database file does not run on every command: a record of a check that passed, kept in the
//! folder of the database, makes the next commands skip it for ten minutes. Without a good record, with an old one, and
//! in the commands that always check, the check runs and fails as it always did.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tasks::{ready, said};

const HEALTH: &str = "the database file failed its health check; restore it from a copy";

fn record_path(sandbox: &Sandbox) -> PathBuf {
    sandbox.house().join(".kioku").join("last-check")
}

fn now() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |found| found.as_secs());
    i64::try_from(since).unwrap_or(0)
}

fn list(sandbox: &Sandbox) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox.kioku(&["list", "--all"]).agent("ana").run()
}

/// A house with one memory, after one command that left the record of a check that passed; the text of the record.
fn settled() -> Result<(Sandbox, String), Box<dyn std::error::Error>> {
    let (sandbox, _) = ready()?;
    sandbox.save("ana", "lesson", "One", "body one")?;
    said(&sandbox, "ana", 0, &["list", "--all"])?;
    let text = fs::read_to_string(record_path(&sandbox))?;
    Ok((sandbox, text))
}

/// The record `text` with its time moved to `seconds` ago (a negative number puts it in the future).
fn aged(text: &str, seconds: i64) -> String {
    let mut fields: Vec<String> = text.trim_end().split(' ').map(str::to_owned).collect();
    if let Some(field) = fields.get_mut(2) {
        *field = now().saturating_sub(seconds).to_string();
    }
    format!("{}\n", fields.join(" "))
}

/// The record `text` with its field number `index` (from 0) put as `value`.
fn with_field(text: &str, index: usize, value: &str) -> String {
    let mut fields: Vec<String> = text.trim_end().split(' ').map(str::to_owned).collect();
    if let Some(field) = fields.get_mut(index) {
        value.clone_into(field);
    }
    format!("{}\n", fields.join(" "))
}

/// Puts `text` in the place of the record, as a plain private file.
fn put(sandbox: &Sandbox, text: &str) -> TestResult {
    let path = record_path(sandbox);
    fs::remove_file(&path).ok();
    fs::write(&path, text)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

/// Damages the database so that its check fails, and nothing else notices.
fn damage(sandbox: &Sandbox) -> TestResult {
    let raw = sandbox.raw()?;
    let triggers: Vec<String> = raw
        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'memory'")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for name in triggers {
        raw.execute_batch(&format!("DROP TRIGGER \"{name}\""))?;
    }
    raw.execute_batch("PRAGMA ignore_check_constraints = ON; UPDATE memory SET kind = 'zzz'")?;
    Ok(())
}

/// What a command says when the check runs and fails, with no record to go by.
fn baseline(sandbox: &Sandbox) -> Result<Out, Box<dyn std::error::Error>> {
    fs::remove_file(record_path(sandbox)).ok();
    let out = list(sandbox)?;
    assert!(out.stderr.contains(HEALTH), "{out:?}");
    assert_eq!(out.code, 3, "{out:?}");
    fs::remove_file(record_path(sandbox)).ok();
    Ok(out)
}

/// Checks that a command fails as `base` did: the check ran.
fn ran(sandbox: &Sandbox, base: &Out, why: &str) -> TestResult {
    let out = list(sandbox)?;
    assert_eq!((out.code, &out.stderr), (base.code, &base.stderr), "{why}");
    Ok(())
}

/// Checks that a command went through a damaged database: the check did not run.
fn skipped(sandbox: &Sandbox, why: &str) -> TestResult {
    let out = list(sandbox)?;
    assert_eq!(out.code, 0, "{why}: {out:?}");
    Ok(())
}

// H2, H3: without a record the command checks and leaves one: a private file of one line that says when it passed.
#[test]
fn without_a_record_the_check_runs_and_leaves_one() -> TestResult {
    let (sandbox, _) = ready()?;
    sandbox.save("ana", "lesson", "One", "body one")?;
    fs::remove_file(record_path(&sandbox)).ok();
    said(&sandbox, "ana", 0, &["list", "--all"])?;
    let text = fs::read_to_string(record_path(&sandbox))?;
    let fields: Vec<&str> = text.trim_end().split(' ').collect();
    assert_eq!(fields.len(), 7, "{text:?}");
    assert_eq!(fields.first(), Some(&"kioku-check"), "{text:?}");
    assert_eq!(fields.get(1), Some(&"1"), "{text:?}");
    let at: i64 = fields.get(2).and_then(|f| f.parse().ok()).unwrap_or(0);
    assert!((now().saturating_sub(10)..=now()).contains(&at), "{text:?}");
    let mode = fs::metadata(record_path(&sandbox))?.permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    damage(&sandbox)?;
    fs::remove_file(record_path(&sandbox))?;
    let out = list(&sandbox)?;
    assert!(out.stderr.contains(HEALTH), "{out:?}");
    assert!(!record_path(&sandbox).exists());
    Ok(())
}

// H2: with a fresh record a damage is not noticed; once the record is older than ten minutes the command fails as
// it always did.
#[test]
fn a_fresh_record_hides_a_damage_until_it_ages() -> TestResult {
    let (sandbox, text) = settled()?;
    damage(&sandbox)?;
    skipped(&sandbox, "a fresh record")?;
    let base = {
        put(&sandbox, &aged(&text, 700))?;
        let out = list(&sandbox)?;
        assert!(out.stderr.contains(HEALTH), "{out:?}");
        out
    };
    assert!(
        !record_path(&sandbox).exists(),
        "a failed check left a record"
    );
    ran(&sandbox, &base, "after the failed check")?;
    Ok(())
}

// H2: the ten minutes, on both sides of the line.
#[test]
fn the_record_counts_for_ten_minutes_and_not_longer() -> TestResult {
    let (sandbox, text) = settled()?;
    damage(&sandbox)?;
    let base = baseline(&sandbox)?;
    for (seconds, checks) in [
        (0, false),
        (540, false),
        (595, false),
        (605, true),
        (660, true),
    ] {
        let record = aged(&text, seconds);
        put(&sandbox, &record)?;
        if checks {
            ran(&sandbox, &base, &format!("{seconds} s old"))?;
        } else {
            skipped(&sandbox, &format!("{seconds} s old"))?;
            assert_eq!(
                fs::read_to_string(record_path(&sandbox))?,
                record,
                "a command that did not check renewed the record at {seconds} s"
            );
        }
    }
    Ok(())
}

// H3: what is not a good record does not count, and the check runs: a date that has not come, a file that cannot be
// read, one of another shape, a link, a file more open than the database, one with two links and a folder.
#[test]
fn what_is_not_a_good_record_does_not_count() -> TestResult {
    let (sandbox, text) = settled()?;
    damage(&sandbox)?;
    let base = baseline(&sandbox)?;
    put(&sandbox, &aged(&text, 5))?;
    skipped(&sandbox, "the control: a good record")?;
    put(&sandbox, &aged(&text, -300))?;
    ran(&sandbox, &base, "a date that has not come")?;
    let shapes = [
        String::new(),
        "hello\n".to_owned(),
        aged(&text, 5).replacen("kioku-check", "kioku-other", 1),
        aged(&text, 5).replacen("kioku-check 1", "kioku-check 2", 1),
        aged(&text, 5).replace(' ', "  "),
        format!("{} extra\n", aged(&text, 5).trim_end()),
        aged(&text, 5)
            .rsplit_once(' ')
            .map_or_else(String::new, |(left, _)| format!("{left}\n")),
        with_field(&aged(&text, 5), 2, "12x"),
        with_field(&aged(&text, 5), 2, "+5"),
        with_field(&aged(&text, 5), 3, "x"),
        with_field(&aged(&text, 5), 6, "other"),
        format!("\u{0}{}", aged(&text, 5)),
    ];
    for (turn, shape) in shapes.iter().enumerate() {
        put(&sandbox, shape)?;
        ran(&sandbox, &base, &format!("shape {turn}: {shape:?}"))?;
    }
    Ok(())
}

// H3: a record that is a link, one more open than the database, one with two links, one nobody may read and a folder
// where the record goes are not records.
#[test]
fn a_link_an_open_file_a_second_link_and_a_folder_are_not_records() -> TestResult {
    let (sandbox, text) = settled()?;
    damage(&sandbox)?;
    let base = baseline(&sandbox)?;
    let good = aged(&text, 5);
    let path = record_path(&sandbox);
    let elsewhere = sandbox.outside().join("record");
    fs::write(&elsewhere, &good)?;
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o600))?;
    fs::remove_file(&path).ok();
    symlink(&elsewhere, &path)?;
    ran(&sandbox, &base, "a link")?;
    for mode in [0o644, 0o660, 0o606, 0o666] {
        put(&sandbox, &good)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
        ran(&sandbox, &base, &format!("mode {mode:o}"))?;
    }
    put(&sandbox, &good)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400))?;
    skipped(&sandbox, "a record that nobody can write counts")?;
    put(&sandbox, &good)?;
    fs::hard_link(&path, sandbox.outside().join("second"))?;
    ran(&sandbox, &base, "a second link")?;
    fs::remove_file(&path).ok();
    fs::create_dir(&path)?;
    ran(&sandbox, &base, "a folder")?;
    fs::remove_dir(&path)?;
    put(&sandbox, &good)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000))?;
    if fs::File::open(&path).is_err() {
        ran(&sandbox, &base, "a file nobody reads")?;
    }
    Ok(())
}

// H3: a record that speaks of another database file does not count: a copy moved over the file, or the database of
// another house written into the same file.
#[test]
fn a_record_of_another_database_file_does_not_count() -> TestResult {
    let (sandbox, text) = settled()?;
    damage(&sandbox)?;
    let base = baseline(&sandbox)?;
    put(&sandbox, &aged(&text, 5))?;
    skipped(&sandbox, "the control: the same file")?;
    let copy = sandbox.house().join(".kioku").join("restored.db");
    fs::copy(sandbox.database(), &copy)?;
    fs::rename(&copy, sandbox.database())?;
    ran(&sandbox, &base, "a copy moved over the file")?;
    let (other, _) = settled()?;
    damage(&other)?;
    let (sandbox, text) = settled()?;
    put(&sandbox, &aged(&text, 5))?;
    fs::copy(other.database(), sandbox.database())?;
    let out = list(&sandbox)?;
    assert!(
        out.stderr.contains(HEALTH),
        "the database of another house: {out:?}"
    );
    Ok(())
}

// H4: a record that cannot be written does not make the command fail: it answers, leaves no half file, and the next
// command checks again.
#[test]
fn a_record_that_cannot_be_written_does_not_fail_the_command() -> TestResult {
    let (sandbox, _) = settled()?;
    let path = record_path(&sandbox);
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    fs::write(path.join("keep"), "x")?;
    for _ in 0..2 {
        let out = said(&sandbox, "ana", 0, &["list", "--all"])?;
        assert!(out.stderr.is_empty(), "{out:?}");
    }
    assert!(path.join("keep").exists());
    for entry in fs::read_dir(sandbox.house().join(".kioku"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let half = Path::new(&name).extension().is_some_and(|ext| ext == "tmp");
        assert!(!half, "a half file was left: {name}");
    }
    damage(&sandbox)?;
    let out = list(&sandbox)?;
    assert!(out.stderr.contains(HEALTH), "{out:?}");
    Ok(())
}

// H5: a check that fails says what it always said, leaves no record, and takes the old one away: every command after
// it checks and fails the same.
#[test]
fn a_failed_check_leaves_no_record_and_drops_the_old_one() -> TestResult {
    let (sandbox, text) = settled()?;
    damage(&sandbox)?;
    let base = baseline(&sandbox)?;
    put(&sandbox, &aged(&text, 700))?;
    ran(&sandbox, &base, "the old record")?;
    assert!(
        !record_path(&sandbox).exists(),
        "a failed check left a record"
    );
    ran(&sandbox, &base, "the next command")?;
    assert!(
        !record_path(&sandbox).exists(),
        "a failed check left a record"
    );
    Ok(())
}

// H6: `kioku admin doctor` checks whatever the record says, fails like any command on a damaged database, and takes
// the record away so that the next command fails too.
#[test]
fn doctor_checks_with_a_fresh_record() -> TestResult {
    let (sandbox, text) = settled()?;
    let doctor = |sandbox: &Sandbox| sandbox.kioku(&["admin", "doctor"]).agent("pat").run();
    let healthy = doctor(&sandbox)?;
    assert_eq!(healthy.code, 0, "{healthy:?}");
    assert!(healthy.stdout.contains("cell_size_check"), "{healthy:?}");
    damage(&sandbox)?;
    let base = baseline(&sandbox)?;
    put(&sandbox, &aged(&text, 5))?;
    skipped(&sandbox, "the control: a command with a fresh record")?;
    let out = doctor(&sandbox)?;
    assert_eq!(
        (out.code, &out.stderr),
        (base.code, &base.stderr),
        "{out:?}"
    );
    assert!(!record_path(&sandbox).exists(), "doctor left a record");
    ran(&sandbox, &base, "the command after doctor")?;
    Ok(())
}

// H6: a command that has a migration to run checks whatever the record says.
#[test]
fn a_migration_checks_with_a_fresh_record() -> TestResult {
    let (sandbox, text) = settled()?;
    damage(&sandbox)?;
    let base = baseline(&sandbox)?;
    put(&sandbox, &aged(&text, 5))?;
    skipped(&sandbox, "the control: nothing to migrate")?;
    sandbox
        .raw()?
        .execute_batch("UPDATE meta SET value = '19' WHERE key = 'schema_version'")?;
    ran(&sandbox, &base, "a migration is waiting")?;
    Ok(())
}

// H2: several commands at once with an old record all go through and leave one good record and no half file.
#[test]
fn several_commands_at_once_with_an_old_record_all_go_through() -> TestResult {
    let (sandbox, text) = settled()?;
    put(&sandbox, &aged(&text, 700))?;
    let outs: Vec<Result<Out, String>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| list(&sandbox).map_err(|why| why.to_string())))
            .collect();
        runs.into_iter()
            .map(|run| run.join().unwrap_or_else(|_| Err("panicked".to_owned())))
            .collect()
    });
    for out in outs {
        let out = out?;
        assert_eq!(out.code, 0, "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
    }
    damage(&sandbox)?;
    skipped(&sandbox, "the record that the commands left")?;
    for entry in fs::read_dir(sandbox.house().join(".kioku"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let half = Path::new(&name).extension().is_some_and(|ext| ext == "tmp");
        assert!(!half, "a half file was left: {name}");
    }
    Ok(())
}

// H7: what does not change in every command still runs with a fresh record: the mark that says the file is a Kioku
// database and the checks of the file and of its place.
#[test]
fn the_other_checks_still_run_with_a_fresh_record() -> TestResult {
    let (sandbox, text) = settled()?;
    sandbox.raw()?.pragma_update(None, "application_id", 5)?;
    let out = list(&sandbox)?;
    assert!(out.stderr.contains("not a Kioku database"), "{out:?}");
    sandbox
        .raw()?
        .pragma_update(None, "application_id", 0x4B49_4F4B)?;
    put(&sandbox, &aged(&text, 5))?;
    skipped(&sandbox, "the control: the mark is back")?;
    let real = sandbox.outside().join("real.db");
    fs::rename(sandbox.database(), &real)?;
    symlink(&real, sandbox.database())?;
    let out = list(&sandbox)?;
    assert!(out.stderr.contains("is a link"), "{out:?}");
    Ok(())
}
