//! Helpers shared by the unit tests.

use crate::tree::Tree;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A folder that is removed when it goes out of scope.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("kioku-xtask-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn write(&self, relative: &str, text: &str) {
        self.write_bytes(relative, text.as_bytes());
    }

    pub fn write_bytes(&self, relative: &str, bytes: &[u8]) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    pub fn tree(&self) -> Tree {
        Tree::walk(&self.0).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

/// Program header kinds of an ELF file that the tests build.
pub const PT_LOAD: u32 = 1;
/// The segment that lists what the program is linked to.
pub const PT_DYNAMIC: u32 = 2;
/// The segment that names the loader.
pub const PT_INTERP: u32 = 3;

fn eight(number: usize) -> [u8; 8] {
    u64::try_from(number).unwrap().to_le_bytes()
}

/// The entries of a dynamic segment, closed by the empty entry.
pub fn dynamic(tags: &[u64]) -> Vec<u8> {
    let mut entries: Vec<u64> = tags.iter().flat_map(|tag| [*tag, 0]).collect();
    entries.extend([0, 0]);
    entries.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// A small 64-bit little-endian ELF file with one program header for each `(kind, content)`.
pub fn elf(segments: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let table_end = 64usize.saturating_add(56usize.saturating_mul(segments.len()));
    let mut out = vec![0u8; 64];
    out[..4].copy_from_slice(b"\x7fELF");
    out[4] = 2;
    out[5] = 1;
    out[32..40].copy_from_slice(&eight(64));
    out[54..56].copy_from_slice(&56u16.to_le_bytes());
    out[56..58].copy_from_slice(&u16::try_from(segments.len()).unwrap().to_le_bytes());
    let mut data: Vec<u8> = Vec::new();
    for (kind, content) in segments {
        let mut header = vec![0u8; 56];
        header[..4].copy_from_slice(&kind.to_le_bytes());
        header[8..16].copy_from_slice(&eight(table_end.saturating_add(data.len())));
        header[32..40].copy_from_slice(&eight(content.len()));
        out.extend(header);
        data.extend(content);
    }
    out.extend(data);
    out
}

/// What a static-pie executable looks like to the check: a dynamic segment with no library and no loader.
pub fn static_elf() -> Vec<u8> {
    elf(&[(PT_LOAD, vec![1, 2, 3]), (PT_DYNAMIC, dynamic(&[]))])
}
