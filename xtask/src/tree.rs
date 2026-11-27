//! The set of files a check looks at.

use crate::runner::Runner;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A project folder and the files in it that count.
#[derive(Debug)]
pub struct Tree {
    root: PathBuf,
    files: Vec<PathBuf>,
}

impl Tree {
    /// Lists the files with git when the folder is a repository, and by walking it otherwise.
    ///
    /// # Errors
    /// Returns an error when the folder cannot be read.
    pub fn load(root: &Path, runner: &dyn Runner) -> io::Result<Self> {
        if root.join(".git").exists() {
            let args = [
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ];
            if let Ok(ran) = runner.run("git", &args, root)
                && ran.success()
            {
                return Ok(Self::from_listing(root, &ran.output));
            }
        }
        Self::walk(root)
    }

    /// Builds a tree from the NUL-separated output of `git ls-files -z`.
    #[must_use]
    pub fn from_listing(root: &Path, listing: &str) -> Self {
        let mut files: Vec<PathBuf> = listing
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(PathBuf::from)
            .filter(|path| is_regular(&root.join(path)))
            .collect();
        files.sort();
        files.dedup();
        Self {
            root: root.to_path_buf(),
            files,
        }
    }

    /// Lists every regular file under `root`, leaving out `.git` and the top-level `target`.
    ///
    /// # Errors
    /// Returns an error when a folder cannot be read.
    pub fn walk(root: &Path) -> io::Result<Self> {
        let mut files = Vec::new();
        walk_dir(root, root, &mut files)?;
        files.sort();
        Ok(Self {
            root: root.to_path_buf(),
            files,
        })
    }

    /// The folder the paths are relative to.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The files, relative to the root and sorted.
    #[must_use]
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Reads a file given relative to the root.
    ///
    /// # Errors
    /// Returns an error when the file cannot be read.
    pub fn read(&self, relative: &Path) -> io::Result<Vec<u8>> {
        fs::read(self.root.join(relative))
    }
}

fn is_regular(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
}

fn walk_dir(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            if dir == root && name == "target" {
                continue;
            }
            walk_dir(root, &path, out)?;
        } else if kind.is_file()
            && let Ok(relative) = path.strip_prefix(root)
        {
            out.push(relative.to_path_buf());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::fake::Fake;
    use crate::testutil::TempDir;

    #[test]
    fn walking_skips_git_and_the_top_level_target() {
        let dir = TempDir::new();
        dir.write("a.txt", "x");
        dir.write("src/b.rs", "x");
        dir.write(".git/config", "x");
        dir.write("target/debug/c", "x");
        dir.write("src/target/d.rs", "x");
        let files: Vec<String> = dir
            .tree()
            .files()
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        assert_eq!(files, vec!["a.txt", "src/b.rs", "src/target/d.rs"]);
    }

    #[test]
    fn a_git_listing_is_used_and_missing_files_are_dropped() {
        let dir = TempDir::new();
        dir.write("a.txt", "x");
        dir.write(".git/HEAD", "x");
        let fake = Fake::new(&[("ls-files", Some((0, "a.txt\0gone.txt\0")))]);
        let tree = Tree::load(dir.path(), &fake).unwrap();
        assert_eq!(tree.files(), [PathBuf::from("a.txt")]);
    }

    #[test]
    fn without_git_the_folder_is_walked() {
        let dir = TempDir::new();
        dir.write("a.txt", "x");
        let fake = Fake::new(&[]);
        let tree = Tree::load(dir.path(), &fake).unwrap();
        assert_eq!(tree.files(), [PathBuf::from("a.txt")]);
        assert_eq!(fake.calls(), Vec::<String>::new());
    }
}
