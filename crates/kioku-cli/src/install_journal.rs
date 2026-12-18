//! What a run of the installer made, so that a run that stops can put everything back: the folders and files it created,
//! the files it changed, with the bytes they had, and the files and folders it took away.

use crate::install_atomic::restore;
use kioku_core::platform::CreateMode;
use std::path::{Path, PathBuf};

/// A file that was changed or taken away: where it is, what it held and its mode.
struct Changed {
    path: PathBuf,
    bytes: Vec<u8>,
    mode: u32,
}

/// The list of what a run made.
#[derive(Default)]
pub(crate) struct Journal {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
    changed: Vec<Changed>,
    gone_files: Vec<Changed>,
    gone_folders: Vec<(PathBuf, u32)>,
    stuck: Vec<PathBuf>,
}

impl Journal {
    /// Makes `folder` and the folders above it that are missing, each with `mode`, and remembers the ones it made.
    pub(crate) fn make_folders(&mut self, folder: &Path, mode: u32) -> std::io::Result<()> {
        let missing: Vec<&Path> = folder
            .ancestors()
            .take_while(|above| !above.exists())
            .collect();
        for above in missing.into_iter().rev() {
            std::fs::DirBuilder::new().create_mode(mode).create(above)?;
            self.folders.push(above.to_path_buf());
        }
        Ok(())
    }

    /// Whether the run made, changed or took away anything so far.
    pub(crate) fn touched(&self) -> bool {
        !(self.folders.is_empty()
            && self.files.is_empty()
            && self.changed.is_empty()
            && self.gone_files.is_empty()
            && self.gone_folders.is_empty()
            && self.stuck.is_empty())
    }

    /// How many folders were made so far.
    pub(crate) fn folders_made(&self) -> usize {
        self.folders.len()
    }

    /// The folders made after the first `from`.
    pub(crate) fn folders_since(&self, from: usize) -> Vec<PathBuf> {
        self.folders.iter().skip(from).cloned().collect()
    }

    /// A file that this run made.
    pub(crate) fn made_file(&mut self, path: PathBuf) {
        self.files.push(path);
    }

    /// A file that this run changed, with what it held and its mode.
    pub(crate) fn changed_file(&mut self, path: PathBuf, bytes: Vec<u8>, mode: u32) {
        self.changed.push(Changed { path, bytes, mode });
    }

    /// A file that this run took away, with what it held and its mode.
    pub(crate) fn removed_file(&mut self, path: PathBuf, bytes: Vec<u8>, mode: u32) {
        self.gone_files.push(Changed { path, bytes, mode });
    }

    /// A folder that this run took away, with its mode.
    pub(crate) fn removed_folder(&mut self, path: PathBuf, mode: u32) {
        self.gone_folders.push((path, mode));
    }

    /// A path that a failed rollback could not put back, so that copies stay and the path is named.
    pub(crate) fn stuck(&mut self, path: PathBuf) {
        self.stuck.push(path);
    }

    /// Makes again the folders and the files that were taken away, puts back every file that was changed, and then takes away
    /// the files and the folders that were made. Says the files and the folders that could not be put back; when there is
    /// one, nothing is taken away, so that the copies stay.
    pub(crate) fn undo(&mut self) -> Vec<PathBuf> {
        let mut failed = std::mem::take(&mut self.stuck);
        for (folder, mode) in self.gone_folders.drain(..).rev() {
            if std::fs::DirBuilder::new()
                .create_mode(mode)
                .create(&folder)
                .is_err()
            {
                failed.push(folder);
            }
        }
        for file in self.gone_files.drain(..).rev() {
            if restore(&file.path, &file.bytes, file.mode).is_err() {
                failed.push(file.path);
            }
        }
        for file in self.changed.drain(..).rev() {
            if restore(&file.path, &file.bytes, file.mode).is_err() {
                failed.push(file.path);
            }
        }
        if failed.is_empty() {
            for path in self.files.drain(..).rev() {
                std::fs::remove_file(path).ok();
            }
            for folder in self.folders.drain(..).rev() {
                std::fs::remove_dir(folder).ok();
            }
        }
        failed
    }
}
