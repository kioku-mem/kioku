//! The notes of a session on disk: one private file for each session in the folder `session` of the house, kept
//! outside the database. A lock file makes two commands at once take turns.

use crate::failure::Failure;
use crate::nucleus::Notes;
use kioku_core::platform::CreateMode;
use kioku_core::task_session::session_file;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A session that was written less than this long ago is alive.
const ALIVE: Duration = Duration::from_hours(24);
const FOLDER: &str = "session";
const ARCHIVE: &str = "archive";
const LOCK: &str = ".lock";

/// The folder of the notes of a house.
pub(crate) struct Folder {
    pub(crate) dir: PathBuf,
}

/// What stops the notes of a session from being read.
pub(crate) enum Trouble {
    /// The file was not made by this program; it was moved to the path.
    Damaged(PathBuf),
    /// The file is not made by this program and it could not be moved.
    Stuck(PathBuf, io::Error),
    /// The file could not be read; it was not touched.
    Unreadable(PathBuf, io::Error),
}

impl Trouble {
    /// The refusal that tells the person what happened and what to do.
    pub(crate) fn failure(&self) -> Failure {
        Failure::refused(match self {
            Self::Damaged(to) => format!(
                "the notes of this session were damaged and were moved aside to {}; the session goes on with empty notes: write again what still holds",
                to.display()
            ),
            Self::Stuck(at, why) => format!(
                "the notes of this session are damaged and the program could not move it aside ({why}): {}; nothing was changed",
                at.display()
            ),
            Self::Unreadable(at, why) => format!(
                "the notes of this session cannot be read ({why}): {}; nothing was changed",
                at.display()
            ),
        })
    }
}

/// What closing a session did.
pub(crate) enum Closed {
    /// The notes and the rung went to the archive.
    Archived,
    /// They were in the archive already.
    AlreadyArchived,
    /// There was nothing to archive.
    Empty,
    /// The file was damaged: it was moved aside and nothing was archived.
    Damaged(PathBuf),
}

fn failed(what: &str, at: &Path, why: &io::Error) -> Failure {
    Failure::refused(format!(
        "cannot {what} ({why}): {}; nothing was changed",
        at.display()
    ))
}

fn make_private_dir(path: &Path) -> io::Result<()> {
    match fs::DirBuilder::new().create_mode(0o700).create(path) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
        _ => Ok(()),
    }
}

impl Folder {
    /// The folder of the house. The house must have its `.kioku` folder; nothing is created here.
    ///
    /// # Errors
    /// Returns a failure that names `KIOKU_HOME` when the folder is not a house.
    pub(crate) fn of(home: &Path) -> Result<Self, Failure> {
        let marked = home.join(kioku_core::home::MARK_DIR);
        if !marked.is_dir() {
            return Err(Failure::no_home(format!(
                "{} is not a house: it has no .kioku folder; set KIOKU_HOME to the folder of the house",
                home.display()
            )));
        }
        Ok(Self {
            dir: marked.join(FOLDER),
        })
    }

    pub(crate) fn live(&self, session: &str) -> PathBuf {
        self.dir.join(session_file(session, ".json"))
    }

    pub(crate) fn archived(&self, session: &str) -> PathBuf {
        self.dir.join(ARCHIVE).join(session_file(session, ".json"))
    }

    /// The file that records that the session was warned of a full window.
    pub(crate) fn warned(&self, session: &str) -> PathBuf {
        self.dir.join(session_file(session, ".warned"))
    }

    /// Makes the folder of the sessions, private, when it is not there.
    ///
    /// # Errors
    /// Returns the error of the system when the folder cannot be made.
    pub(crate) fn make_dir(&self) -> io::Result<()> {
        make_private_dir(&self.dir)
    }

    /// Whether the session is alive: its file is there, not archived, and was written less than a day ago.
    pub(crate) fn is_alive(&self, session: &str) -> bool {
        let written = fs::metadata(self.live(session)).and_then(|found| found.modified());
        // A file dated in the future counts as written now.
        written.is_ok_and(|at| match SystemTime::now().duration_since(at) {
            Ok(age) => age < ALIVE,
            Err(_) => true,
        })
    }

    fn lock(&self) -> Result<File, Failure> {
        let held = make_private_dir(&self.dir)
            .and_then(|()| {
                OpenOptions::new()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .create_mode(0o600)
                    .open(self.dir.join(LOCK))
            })
            .and_then(|file| file.lock().map(|()| file));
        held.map_err(|why| failed("lock the notes", &self.dir, &why))
    }

    fn exists(&self, session: &str) -> bool {
        self.live(session).exists() || self.archived(session).exists()
    }

    /// Reads the notes of a session. A session that was closed and is picked up again gets its archive back.
    fn read(&self, session: &str) -> Result<Notes, Trouble> {
        let live = self.live(session);
        let archived = self.archived(session);
        if !live.exists() && archived.exists() {
            let back = fs::rename(&archived, &live).and_then(|()| {
                OpenOptions::new()
                    .write(true)
                    .open(&live)?
                    .set_modified(SystemTime::now())
            });
            back.map_err(|why| Trouble::Unreadable(archived.clone(), why))?;
        }
        let bytes = match fs::read(&live) {
            Ok(bytes) => bytes,
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Notes::default()),
            Err(why) => return Err(Trouble::Unreadable(live, why)),
        };
        match String::from_utf8(bytes)
            .ok()
            .and_then(|t| Notes::decode(&t))
        {
            Some(notes) => Ok(notes),
            None => Err(self.set_aside(session, &live)),
        }
    }

    fn set_aside(&self, session: &str, live: &Path) -> Trouble {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        for turn in 0..1000_u32 {
            let to = self
                .dir
                .join(session_file(session, &format!(".damaged-{stamp}-{turn}")));
            if to.symlink_metadata().is_ok() {
                continue;
            }
            return match fs::rename(live, &to) {
                Ok(()) => Trouble::Damaged(to),
                Err(why) => Trouble::Stuck(live.to_path_buf(), why),
            };
        }
        Trouble::Stuck(
            live.to_path_buf(),
            io::Error::other("no free name for the copy"),
        )
    }

    fn write(&self, session: &str, notes: &Notes) -> io::Result<()> {
        let temporary = self.dir.join(format!(".{}", session_file(session, ".tmp")));
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .create_mode(0o600)
            .open(&temporary)?;
        file.write_all(notes.encode().as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, self.live(session))
    }

    /// Reads the notes of a session. Reading never creates a folder and never renews the time of the file.
    ///
    /// # Errors
    /// Returns the refusal for a file that is damaged or cannot be read.
    pub(crate) fn notes(&self, session: &str) -> Result<Notes, Failure> {
        if !self.exists(session) {
            return Ok(Notes::default());
        }
        let _turn = self.lock()?;
        self.read(session).map_err(|trouble| trouble.failure())
    }

    /// Changes the notes of a session under the lock: reads them, lets `change` work on them and, when it says
    /// yes, writes them. A damaged file is moved aside and the command is refused; the next one starts empty.
    ///
    /// # Errors
    /// Returns the refusal for a file that is damaged or cannot be read, what `change` refuses and the failure of
    /// the write.
    pub(crate) fn change<T>(
        &self,
        session: &str,
        change: impl FnOnce(&mut Notes) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let _turn = self.lock()?;
        let mut notes = self.read(session).map_err(|trouble| trouble.failure())?;
        let done = change(&mut notes)?;
        self.write(session, &notes)
            .map_err(|why| failed("write the notes", &self.live(session), &why))?;
        Ok(done)
    }

    /// Like `change`, for a command that must not fail because of the notes: a damaged file is moved aside and the
    /// notes start empty. Returns what to tell the person when the notes could not be kept as they were.
    pub(crate) fn change_anyway(
        &self,
        session: &str,
        change: impl FnOnce(&mut Notes),
    ) -> Option<String> {
        let _turn = match self.lock() {
            Ok(turn) => turn,
            Err(failure) => return Some(failure.message),
        };
        let (mut notes, told) = match self.read(session) {
            Ok(notes) => (notes, None),
            Err(Trouble::Damaged(to)) => (Notes::default(), Some(Trouble::Damaged(to).failure())),
            Err(other) => return Some(other.failure().message),
        };
        change(&mut notes);
        match self.write(session, &notes) {
            Ok(()) => told.map(|failure| failure.message),
            Err(why) => Some(failed("write the notes", &self.live(session), &why).message),
        }
    }

    /// Closes the session: its notes and its rung go to the archive.
    ///
    /// # Errors
    /// Returns the refusal for a file that cannot be read or moved, or a folder that cannot be made.
    pub(crate) fn close(&self, session: &str) -> Result<Closed, Failure> {
        if !self.dir.is_dir() {
            return Ok(Closed::Empty);
        }
        let _turn = self.lock()?;
        let archived = self.archived(session).exists();
        if !self.live(session).exists() {
            return Ok(if archived {
                Closed::AlreadyArchived
            } else {
                Closed::Empty
            });
        }
        let notes = match self.read(session) {
            Ok(notes) => notes,
            Err(Trouble::Damaged(to)) => return Ok(Closed::Damaged(to)),
            Err(other) => return Err(other.failure()),
        };
        let live = self.live(session);
        if notes.is_blank() {
            fs::remove_file(&live).map_err(|why| failed("remove the empty notes", &live, &why))?;
            return Ok(if archived {
                Closed::AlreadyArchived
            } else {
                Closed::Empty
            });
        }
        let archive_dir = self.dir.join(ARCHIVE);
        make_private_dir(&archive_dir)
            .and_then(|()| fs::rename(&live, self.archived(session)))
            .map_err(|why| failed("archive the notes", &live, &why))?;
        Ok(Closed::Archived)
    }
}
