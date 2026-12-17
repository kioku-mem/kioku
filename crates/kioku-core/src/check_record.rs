//! The record of a check of the whole database file that passed: one small file in the folder of the database. While
//! it is fresh and speaks of this very database file, the commands that open the database do not run the check again.

use crate::home::{MARK_DIR, database_path};
use crate::platform::{CreateMode, file_number, links, mode_of};
use rusqlite::Connection;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long the record of a check that passed is believed.
const FRESH_FOR: Duration = Duration::from_mins(10);
/// The name of the record, in the folder of the database.
const FILE: &str = "last-check";
/// The first word of the record and the form it is written in.
const TAG: &str = "kioku-check";
const FORM: &str = "1";
/// The most bytes of a record that are read.
const MOST_BYTES: u64 = 512;
/// The permission bits that the owner of a record may have.
const OWNER_BITS: u32 = 0o600;
/// All the permission bits of a file.
const PERMISSION_BITS: u32 = 0o777;

fn record_path(home: &Path) -> PathBuf {
    home.join(MARK_DIR).join(FILE)
}

fn seconds_now() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|since| since.as_secs())
}

/// Which database file this is: its disk, its number on the disk, when the file was born (when the system says) and
/// the id of the house written in it. A file that replaces the database, a copy moved over it or the database of
/// another house written into the same file gives another text. A copy of the same house written over the very same
/// file, in place, does not. Windows gives no disk and no number, and its birth time alone can pass to a file moved
/// over the old one: there is no identity there, so no record is kept and every command checks.
fn identity(home: &Path, conn: &Connection) -> Option<String> {
    let meta = fs::symlink_metadata(database_path(home)).ok()?;
    let (disk, number) = file_number(&meta)?;
    let born = meta
        .created()
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .map_or_else(
            || "-".to_owned(),
            |since| format!("{}.{:09}", since.as_secs(), since.subsec_nanos()),
        );
    let house: String = conn
        .query_row("SELECT value FROM meta WHERE key = 'house_id'", [], |row| {
            row.get(0)
        })
        .ok()?;
    if house.is_empty() || house.contains(char::is_whitespace) {
        return None;
    }
    Some(format!("{disk} {number} {born} {house}"))
}

/// The text of the record, when the record is a plain file with one link, not more open than the database, and the
/// one that was opened is the one that was looked at, where the system tells.
fn read_record(home: &Path) -> Option<String> {
    let path = record_path(home);
    let found = fs::symlink_metadata(&path).ok()?;
    let base = fs::symlink_metadata(database_path(home)).ok()?;
    let more_open = mode_of(&found) & PERMISSION_BITS & !mode_of(&base);
    if !found.is_file() || links(&found) > 1 || more_open != 0 {
        return None;
    }
    let mut file = File::open(&path).ok()?;
    let opened = file.metadata().ok()?;
    if file_number(&opened) != file_number(&found) {
        return None;
    }
    let mut text = String::new();
    Read::take(&mut file, MOST_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Whether `text` is a record of this database file written no more than ten minutes before `now` (in seconds) and
/// not after it.
fn counts(text: &str, identity: &str, now: u64) -> bool {
    let Some(line) = text.strip_suffix('\n') else {
        return false;
    };
    let mut parts = line.splitn(4, ' ');
    let (Some(TAG), Some(FORM), Some(at), Some(speaks_of)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if at.is_empty() || !at.bytes().all(|byte| byte.is_ascii_digit()) || speaks_of != identity {
        return false;
    }
    let Some(age) = at.parse::<u64>().ok().and_then(|at| now.checked_sub(at)) else {
        return false;
    };
    age <= FRESH_FOR.as_secs()
}

/// Whether there is a record of a check that passed, fresh, about this database file.
pub(crate) fn is_fresh(home: &Path, conn: &Connection) -> bool {
    let (Some(identity), Some(now)) = (identity(home, conn), seconds_now()) else {
        return false;
    };
    read_record(home).is_some_and(|text| counts(&text, &identity, now))
}

fn write_record(home: &Path, conn: &Connection) -> Option<()> {
    let identity = identity(home, conn)?;
    let now = seconds_now()?;
    let base = fs::symlink_metadata(database_path(home)).ok()?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let temporary = home
        .join(MARK_DIR)
        .join(format!("{FILE}.{}.{stamp}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .create_mode(mode_of(&base) & OWNER_BITS)
        .open(&temporary)
        .ok()?;
    let line = format!("{TAG} {FORM} {now} {identity}\n");
    let done = file
        .write_all(line.as_bytes())
        .and_then(|()| fs::rename(&temporary, record_path(home)));
    if done.is_err() {
        fs::remove_file(&temporary).ok();
    }
    done.ok()
}

/// Leaves the record of a check that passed. A record that cannot be written is not a failure: the next command
/// checks again.
pub(crate) fn record(home: &Path, conn: &Connection) {
    write_record(home, conn);
}

/// Takes the record away, when there is one: a check that failed leaves nothing behind that says it passed.
pub(crate) fn forget(home: &Path) {
    fs::remove_file(record_path(home)).ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHO: &str = "7 9 1.000000001 abc";

    fn line(at: &str) -> String {
        format!("{TAG} {FORM} {at} {WHO}\n")
    }

    // the record counts from the moment it was written to ten minutes later, not before and not after.
    #[test]
    fn a_record_counts_for_ten_minutes_and_not_longer() {
        let now = 10_000;
        assert!(counts(&line("10000"), WHO, now));
        assert!(counts(&line("9400"), WHO, now));
        assert!(!counts(&line("9399"), WHO, now));
        assert!(!counts(&line("10001"), WHO, now));
        assert!(!counts(&line("0"), WHO, now));
    }

    // only the exact form counts, and only for the same database file.
    #[test]
    fn only_the_exact_form_for_the_same_file_counts() {
        let now = 10_000;
        for text in [
            String::new(),
            "\n".to_owned(),
            line("10000").trim_end().to_owned(),
            line("10000").replace(TAG, "other"),
            line("10000").replace(" 1 ", " 2 "),
            line("+10000"),
            line("1e4"),
            line("10000 "),
            format!("{}x\n", line("10000").trim_end()),
            format!("{}{}", line("10000"), line("10000")),
            format!("{TAG} {FORM} 10000\n"),
            format!("{TAG} {FORM} 10000 {WHO} extra\n"),
            line("18446744073709551616"),
        ] {
            assert!(!counts(&text, WHO, now), "{text:?}");
        }
        assert!(!counts(&line("10000"), "7 9 1.000000001 abd", now));
        assert!(counts(&line("10000"), WHO, now));
    }
}
