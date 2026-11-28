//! Reading the notes of a session without changing anything: no lock, no folder made, no file moved, no time
//! renewed. `Folder::notes` is for the commands that go on with the session; this is for the ones that only look.

use crate::failure::Failure;
use crate::nucleus::Notes;
use crate::nucleus_disk::Folder;
use std::fs;
use std::io;

impl Folder {
    /// The notes of a session, from its live file or, when it was closed, from its archived one. A session that
    /// has no file has empty notes. Nothing is written, so a closed session stays closed and a damaged file stays
    /// where it is.
    ///
    /// # Errors
    /// Returns a refusal that says `damaged` and where the file is when it is not made by this program, and one that
    /// says it cannot be read when it cannot.
    pub(crate) fn peek(&self, session: &str) -> Result<Notes, Failure> {
        for path in [self.live(session), self.archived(session)] {
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(why) if why.kind() == io::ErrorKind::NotFound => continue,
                Err(why) => {
                    return Err(Failure::refused(format!(
                        "the notes of this session cannot be read ({why}): {}; nothing was changed",
                        path.display()
                    )));
                }
            };
            return String::from_utf8(bytes)
                .ok()
                .and_then(|text| Notes::decode(&text))
                .ok_or_else(|| {
                    Failure::refused(format!(
                        "the notes of this session are damaged: {}; the ladder does not touch them. Name the task with `kioku ladder <task>`; `kioku session show` moves the file aside and starts empty notes",
                        path.display()
                    ))
                });
        }
        Ok(Notes::default())
    }
}
