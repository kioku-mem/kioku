//! Reading the lines of a record from its end, by blocks, up to a reach that bounds the work.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The bytes read at a time.
const BLOCK: u64 = 262_144;
/// The most bytes read from the end of the record: what lies further back is not looked at.
pub(crate) const REACH: u64 = 16_777_216;

/// The lines of a file, the last one first. A line is the bytes between two line breaks; the last one may be cut short
/// where the record was still being written, and the first one read may be cut short by the reach.
pub(crate) struct LinesFromEnd {
    file: File,
    unread: u64,
    left: u64,
    /// The pieces of the line that is not whole yet, in the order they were read: the last one comes first in the file.
    carry: Vec<Vec<u8>>,
    ready: VecDeque<Vec<u8>>,
    done: bool,
    /// The bytes that were looked at for line breaks.
    #[cfg(test)]
    looked: u64,
}

impl LinesFromEnd {
    /// Opens `path` to read it from its end. Waits for a file that has no writer yet (a pipe) until the deadline of
    /// the hook cuts it. `None` when it cannot be opened or sought.
    pub(crate) fn open(path: &Path) -> Option<Self> {
        Self::open_with_reach(path, REACH)
    }

    fn open_with_reach(path: &Path, reach: u64) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let length = file.seek(SeekFrom::End(0)).ok()?;
        Some(Self {
            file,
            unread: length,
            left: reach,
            carry: Vec::new(),
            ready: VecDeque::new(),
            done: false,
            #[cfg(test)]
            looked: 0,
        })
    }

    /// Reads the next block back, and queues the lines that it completes.
    fn fill(&mut self) {
        if self.unread == 0 {
            self.done = true;
            let first = self.take_carry();
            if !first.is_empty() {
                self.ready.push_back(first);
            }
            return;
        }
        if self.left == 0 {
            self.done = true;
            return;
        }
        let size = BLOCK.min(self.unread).min(self.left);
        self.unread = self.unread.saturating_sub(size);
        self.left = self.left.saturating_sub(size);
        let Ok(length) = usize::try_from(size) else {
            self.done = true;
            return;
        };
        let mut block = vec![0_u8; length];
        let read = self
            .file
            .seek(SeekFrom::Start(self.unread))
            .and_then(|_| self.file.read_exact(&mut block));
        if read.is_err() {
            self.done = true;
            return;
        }
        #[cfg(test)]
        {
            self.looked = self
                .looked
                .saturating_add(u64::try_from(block.len()).unwrap_or(u64::MAX));
        }
        let mut parts = block.split(|byte| *byte == b'\n');
        let head = parts.next().unwrap_or_default();
        let mut found: Vec<Vec<u8>> = parts.map(<[u8]>::to_vec).collect();
        if let Some(last) = found.last_mut() {
            last.append(&mut self.take_carry());
        }
        self.carry.push(head.to_vec());
        found.retain(|line| !line.is_empty());
        found.reverse();
        self.ready.extend(found);
    }

    /// The pieces carried, joined in the order of the file; none is left.
    fn take_carry(&mut self) -> Vec<u8> {
        let mut whole = Vec::new();
        for piece in self.carry.drain(..).rev() {
            whole.extend_from_slice(&piece);
        }
        whole
    }
}

impl Iterator for LinesFromEnd {
    type Item = Vec<u8>;

    fn next(&mut self) -> Option<Vec<u8>> {
        loop {
            if let Some(line) = self.ready.pop_front() {
                return Some(line);
            }
            if self.done {
                return None;
            }
            self.fill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("kioku-lines-{name}-{}", std::process::id()));
        std::fs::write(&path, bytes).expect("a file");
        path
    }

    fn lines(path: &Path, reach: u64) -> Vec<String> {
        LinesFromEnd::open_with_reach(path, reach)
            .expect("opens")
            .map(|line| String::from_utf8_lossy(&line).into_owned())
            .collect()
    }

    // the lines come last first; blank lines are skipped; a last line with no break and a file with no break at all
    // are lines too.
    #[test]
    fn lines_come_from_the_end() {
        let path = scratch("order", b"one\ntwo\n\n\nthree\nfour");
        assert_eq!(lines(&path, REACH), ["four", "three", "two", "one"]);
        std::fs::write(&path, b"only").expect("a file");
        assert_eq!(lines(&path, REACH), ["only"]);
        std::fs::write(&path, b"").expect("a file");
        assert!(lines(&path, REACH).is_empty());
        std::fs::remove_file(&path).ok();
    }

    // a line that is longer than a block, and lines that cross the edge of a block, come out whole.
    #[test]
    fn lines_that_cross_a_block_come_out_whole() {
        let long = "x".repeat(700_000);
        let mid = "y".repeat(262_143);
        let text = format!("first\n{long}\n{mid}\nz\n{mid}\nlast");
        let path = scratch("blocks", text.as_bytes());
        let found = lines(&path, REACH);
        assert_eq!(found.len(), 6);
        assert_eq!(found.first().map(String::as_str), Some("last"));
        assert_eq!(found.get(1), Some(&mid));
        assert_eq!(found.get(3), Some(&mid));
        assert_eq!(found.get(4), Some(&long));
        assert_eq!(found.get(5).map(String::as_str), Some("first"));
        std::fs::remove_file(&path).ok();
    }

    // each byte is looked at once for line breaks, however long the line: a line of many blocks is not gone over again
    // with each block that is read.
    #[test]
    fn a_long_line_is_looked_at_once() {
        let text = format!("first\n{}\nlast\n", "x".repeat(4_000_000));
        let path = scratch("once", text.as_bytes());
        let mut lines = LinesFromEnd::open_with_reach(&path, REACH).expect("opens");
        assert_eq!(lines.by_ref().count(), 3);
        assert_eq!(lines.looked, u64::try_from(text.len()).expect("fits"));
        std::fs::remove_file(&path).ok();
    }

    // what lies beyond the reach is not read, and the line the reach cuts is not given.
    #[test]
    fn the_reach_bounds_the_reading() {
        let text = format!("old one\nold two\n{}\nnew\n", "m".repeat(600_000));
        let path = scratch("reach", text.as_bytes());
        let near = lines(&path, 600_010);
        assert_eq!(near.first().map(String::as_str), Some("new"));
        assert_eq!(near.len(), 2);
        let all = lines(&path, REACH);
        assert_eq!(all.len(), 4);
        std::fs::remove_file(&path).ok();
    }

    // something that is not a file with lines gives nothing and does not fail.
    #[test]
    fn what_cannot_be_read_gives_no_lines() {
        assert!(LinesFromEnd::open(Path::new("/nonexistent-record")).is_none());
        let found = LinesFromEnd::open(&std::env::temp_dir()).map_or(0, Iterator::count);
        assert_eq!(found, 0);
    }
}
