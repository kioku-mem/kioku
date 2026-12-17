//! Checks of the place a database file lives in: a local disk, a plain file, no links.

use crate::error::{Error, Result};
use crate::platform::links;
use std::path::{Component, Path, Prefix};

/// File system types that cannot hold a database safely, because their locks do not work.
pub const NETWORK_TYPES: [&str; 9] = [
    "nfs",
    "nfs4",
    "cifs",
    "smb3",
    "smbfs",
    "sshfs",
    "fuse.sshfs",
    "afs",
    "ncpfs",
];

const MOUNT_TABLE: &str = "/proc/self/mountinfo";

fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let code = bytes
            .get(at.saturating_add(1)..at.saturating_add(4))
            .filter(|_| byte == b'\\')
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        if let Some(code) = code {
            out.push(code);
            at = at.saturating_add(4);
        } else {
            out.push(byte);
            at = at.saturating_add(1);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The type of the file system that holds `path`, read from a mount table in the format of
/// `/proc/self/mountinfo`. The deepest mount point that contains the path wins.
#[must_use]
pub fn type_in_table(table: &str, path: &Path) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for line in table.lines() {
        let Some((left, right)) = line.split_once(" - ") else {
            continue;
        };
        let Some(mount) = left.split(' ').nth(4).map(unescape) else {
            continue;
        };
        let Some(kind) = right.split(' ').next() else {
            continue;
        };
        let mount = Path::new(&mount);
        let depth = mount.components().count();
        if path.starts_with(mount) && best.as_ref().is_none_or(|(deepest, _)| depth >= *deepest) {
            best = Some((depth, kind.to_owned()));
        }
    }
    best.map(|(_, kind)| kind)
}

/// The type of the file system that holds `path`, when this system can tell.
#[must_use]
pub fn filesystem_type(path: &Path) -> Option<String> {
    let real = std::fs::canonicalize(path).ok()?;
    let table = std::fs::read_to_string(MOUNT_TABLE).ok()?;
    type_in_table(&table, &real)
}

/// Whether a resolved path is on a share of a server, `\\server\share`: Windows writes a network disk that way.
fn is_share(real: &Path) -> bool {
    matches!(
        real.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..))
    )
}

/// Refuses a database file that is a link, has several hard links, or lives on a network disk.
///
/// # Errors
/// Returns a storage error that says what is wrong with the file.
pub fn check_file(path: &Path) -> Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(Error::Storage(
            "the database file is a link; it must be a plain file".to_owned(),
        ));
    }
    if !meta.is_file() {
        return Err(Error::Storage(
            "the database path is not a plain file".to_owned(),
        ));
    }
    if links(&meta) > 1 {
        return Err(Error::Storage(
            "the database file has more than one hard link; keep a single path to it".to_owned(),
        ));
    }
    if let Some(kind) = filesystem_type(path)
        && NETWORK_TYPES.contains(&kind.as_str())
    {
        return Err(Error::Storage(format!(
            "the database is on a network file system ({kind}); move the house to a local disk"
        )));
    }
    if std::fs::canonicalize(path).is_ok_and(|real| is_share(&real)) {
        return Err(Error::Storage(
            "the database is on a network share; move the house to a local disk".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "\
24 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw
30 24 0:25 / /mnt/share rw,relatime shared:9 - nfs4 server:/share rw
31 30 8:2 / /mnt/share/local rw,relatime shared:10 - ext4 /dev/sdb1 rw
32 24 0:26 / /mnt/with\\040space rw - cifs //host/x rw
";

    #[test]
    fn the_deepest_mount_wins() {
        let kind = |path: &str| type_in_table(TABLE, Path::new(path));
        assert_eq!(kind("/data/a/db").as_deref(), Some("ext4"));
        assert_eq!(kind("/mnt/share/db").as_deref(), Some("nfs4"));
        assert_eq!(kind("/mnt/share/local/db").as_deref(), Some("ext4"));
        assert_eq!(kind("/mnt/with space/db").as_deref(), Some("cifs"));
    }

    #[test]
    fn a_table_without_a_match_gives_none() {
        assert_eq!(type_in_table("garbage\n", Path::new("/x")), None);
    }

    #[test]
    fn network_types_are_refused() {
        for kind in ["nfs", "nfs4", "cifs", "fuse.sshfs"] {
            assert!(NETWORK_TYPES.contains(&kind));
        }
        assert!(!NETWORK_TYPES.contains(&"ext4"));
    }

    // a path of Windows on a share of a server, written plain or long, is a share; one on a disk with a letter is not,
    // and on Unix nothing is.
    #[test]
    fn only_a_path_of_a_server_share_is_a_share() {
        for share in [r"\\server\share\kioku.db", r"\\?\UNC\server\share\kioku.db"] {
            assert_eq!(is_share(Path::new(share)), cfg!(windows), "{share}");
        }
        for local in [
            r"C:\house\kioku.db",
            r"\\?\C:\house\kioku.db",
            "/house/kioku.db",
        ] {
            assert!(!is_share(Path::new(local)), "{local}");
        }
    }
}
