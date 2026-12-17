//! The folder of the installer, `.config/kioku` in the home of the user: the lock that one run holds, the copies of the
//! files that it changes and the manifest. Everything in it is for the user alone: folders in mode 700 and files in 600.

use crate::failure::Failure;
use crate::install_atomic::create;
use crate::install_file::shown;
use crate::install_journal::Journal;
use kioku_core::platform::CreateMode;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The mode of the folders of the state.
const FOLDER_MODE: u32 = 0o700;
/// The mode of the files of the state.
const FILE_MODE: u32 = 0o600;
/// The seconds in a day.
const DAY: u64 = 86_400;
/// How many copies of the same second a run looks for before it gives up.
const MAX_SAME_SECOND: u32 = 1000;
/// How many copies of files of the same name in one platform a run makes before it gives up.
const MAX_SAME_NAME: u32 = 1000;

/// The folder of the state in the home of the user.
pub(crate) fn folder_of(user: &Path) -> PathBuf {
    user.join(".config").join("kioku")
}

/// The year, month and day of a count of days since 1970-01-01.
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days.saturating_add(719_468);
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = doe
        .saturating_sub(doe / 1_460)
        .saturating_add(doe / 36_524)
        .saturating_sub(doe / 146_096)
        / 365;
    let doy = doe.saturating_sub(
        yoe.saturating_mul(365)
            .saturating_add(yoe / 4)
            .saturating_sub(yoe / 100),
    );
    let mp = doy.saturating_mul(5).saturating_add(2) / 153;
    let day = doy
        .saturating_sub(mp.saturating_mul(153).saturating_add(2) / 5)
        .saturating_add(1);
    let month = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    let year = era
        .saturating_mul(400)
        .saturating_add(yoe)
        .saturating_add(u64::from(month <= 2));
    (year, month, day)
}

/// The moment in UTC as `YYYYMMDDTHHMMSSZ`.
fn stamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (year, month, day) = civil(seconds / DAY);
    let rest = seconds % DAY;
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn cannot(what: &str, path: &Path, error: &std::io::Error) -> Failure {
    Failure::refused(format!(
        "{what} {}: {}",
        shown(path),
        crate::hookup_trust::plain(&error.to_string())
    ))
}

/// The folder of the state while one run holds its lock.
pub(crate) struct State {
    dir: PathBuf,
    /// Kept open: the lock lasts as long as this file does.
    _lock: File,
    backups: Option<PathBuf>,
}

impl State {
    /// Makes the folder when it is missing and takes the lock. A run that finds the lock held by another is refused.
    pub(crate) fn take(user: &Path, journal: &mut Journal) -> Result<Self, Failure> {
        let dir = folder_of(user);
        journal
            .make_folders(&dir, FOLDER_MODE)
            .map_err(|error| cannot("cannot make the folder", &dir, &error))?;
        let path = dir.join("lock");
        let made = !path.exists();
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .create_mode(FILE_MODE)
            .open(&path)
            .map_err(|error| cannot("cannot open the lock", &path, &error))?;
        if made {
            journal.made_file(path.clone());
        }
        match lock.try_lock() {
            Ok(()) => Ok(Self {
                dir,
                _lock: lock,
                backups: None,
            }),
            Err(TryLockError::WouldBlock) => Err(Failure::refused(format!(
                "another run of the installer holds the lock {}\nhint: wait until it ends and run this again",
                shown(&path)
            ))),
            Err(TryLockError::Error(error)) => Err(cannot("cannot take the lock", &path, &error)),
        }
    }

    /// The folder of the state.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder of the copies of this run, made on the first call: `backups/<stamp>-<n>`, where `n` is the first number
    /// that no other run of the same second has taken.
    fn backups_folder(&mut self, journal: &mut Journal) -> std::io::Result<PathBuf> {
        if let Some(found) = &self.backups {
            return Ok(found.clone());
        }
        let root = self.dir.join("backups");
        let moment = stamp();
        for number in 1..=MAX_SAME_SECOND {
            let folder = root.join(format!("{moment}-{number}"));
            if !folder.exists() {
                journal.make_folders(&folder, FOLDER_MODE)?;
                self.backups = Some(folder.clone());
                return Ok(folder);
            }
        }
        Err(std::io::Error::other(
            "no free name for the folder of the copies",
        ))
    }

    /// Keeps a copy of a file, byte for byte, in the folder of its platform, under the name of the file; when a copy of another
    /// file of the same name is there already, under the name followed by `.2`, `.3` and so on.
    pub(crate) fn back_up(
        &mut self,
        (platform, name): (&str, &str),
        bytes: &[u8],
        journal: &mut Journal,
    ) -> Result<PathBuf, Failure> {
        let folder = self
            .backups_folder(journal)
            .map(|root| root.join(platform))
            .and_then(|folder| journal.make_folders(&folder, FOLDER_MODE).map(|()| folder))
            .map_err(|error| cannot("cannot make the copy in", &self.dir, &error))?;
        let mut path = folder.join(name);
        for number in 2..=MAX_SAME_NAME {
            match create(&path, bytes, FILE_MODE) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    path = folder.join(format!("{name}.{number}"));
                }
                Err(error) => return Err(cannot("cannot make the copy", &path, &error)),
                Ok(()) => {
                    journal.made_file(path.clone());
                    return Ok(path);
                }
            }
        }
        let error = std::io::Error::from(ErrorKind::AlreadyExists);
        Err(cannot("cannot make the copy", &path, &error))
    }
}
