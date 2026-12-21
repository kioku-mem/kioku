//! The files of `kioku sync`: a package has the whole memory, so its file is of its owner alone and never takes the place
//! of another one.

use crate::failure::Failure;
use crate::session;
use kioku_core::render::escape_line;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;

/// The largest package that is read: far over the one of a house of years, and under what fills the memory of a machine.
const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;

/// Reads a package from `input`, which `from` names in the refusals.
pub(crate) fn read(input: &mut dyn Read, from: &str) -> Result<String, Failure> {
    let mut bytes = Vec::new();
    input
        .take(MAX_PACKAGE_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| {
            Failure::refused(format!("cannot read the package from {from}: {error}"))
        })?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PACKAGE_BYTES {
        return Err(Failure::refused(format!(
            "the package from {from} is over 512 MiB, more than this program reads; nothing was imported"
        )));
    }
    String::from_utf8(bytes).map_err(|_| {
        Failure::refused(format!(
            "what came from {from} is not a package: it is not text; nothing was imported"
        ))
    })
}

/// A path as the person gave it, from the folder of the call.
fn whole(path: &str) -> Result<PathBuf, Failure> {
    Ok(session::current_dir()?.join(path))
}

/// Reads the package of a file.
pub(crate) fn load(path: &str) -> Result<String, Failure> {
    let shown = format!("'{}'", escape_line(path));
    let mut file = File::open(whole(path)?)
        .map_err(|error| Failure::usage(format!("cannot open {shown}: {error}")))?;
    read(&mut file, &shown)
}

/// Writes a package in a new file that only its owner reads.
pub(crate) fn store(path: &str, text: &str) -> Result<(), Failure> {
    let shown = escape_line(path);
    let place = whole(path)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&place).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            Failure::refused(format!(
                "there is already a file at '{shown}'; give --out a name that is free"
            ))
        } else {
            Failure::refused(format!("cannot write '{shown}': {error}"))
        }
    })?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| {
            std::fs::remove_file(&place).ok();
            Failure::refused(format!("cannot write '{shown}': {error}"))
        })
}
