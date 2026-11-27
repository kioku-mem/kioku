//! Writes the staged content to a scratch folder, so the checks judge what is about to be committed.

use crate::runner::Runner;
use std::fs;
use std::path::Path;

fn name_of(path: Option<&Path>) -> Option<&str> {
    path?.file_name()?.to_str()
}

/// Replaces the content of `target` with the files in the git index of the repository at `repo`.
///
/// `target` must be a folder named `tree` inside a folder named `kioku-check`; anything else is refused.
///
/// # Errors
/// Returns a message when the folder is refused, cannot be prepared, or git fails.
pub fn export_index(runner: &dyn Runner, repo: &Path, target: &Path) -> Result<(), String> {
    if name_of(Some(target)) != Some("tree") || name_of(target.parent()) != Some("kioku-check") {
        return Err("refusing to clear a folder that is not named kioku-check/tree".to_owned());
    }
    if target.exists() {
        fs::remove_dir_all(target)
            .map_err(|error| format!("cannot clear the scratch folder: {error}"))?;
    }
    fs::create_dir_all(target)
        .map_err(|error| format!("cannot create the scratch folder: {error}"))?;
    let prefix = format!("--prefix={}/", target.display());
    let ran = runner
        .run(
            "git",
            &["checkout-index", "--all", "--force", &prefix],
            repo,
        )
        .map_err(|error| format!("could not start git: {error}"))?;
    if ran.success() {
        Ok(())
    } else {
        Err(ran.tail(10).join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::SystemRunner;
    use crate::runner::fake::Fake;
    use crate::testutil::TempDir;
    use std::fs;

    #[test]
    fn folders_that_are_not_the_scratch_folder_are_refused() {
        let dir = TempDir::new();
        dir.write("keep/a.txt", "x");
        let fake = Fake::new(&[]);
        for target in [
            dir.path().join("keep"),
            dir.path().join("tree"),
            dir.path().join("kioku-check"),
        ] {
            assert!(
                export_index(&fake, dir.path(), &target).is_err(),
                "{}",
                target.display()
            );
        }
        assert!(dir.path().join("keep/a.txt").exists());
        assert_eq!(fake.calls(), Vec::<String>::new());
    }

    #[test]
    fn old_content_is_cleared_and_git_writes_the_index_there() {
        let dir = TempDir::new();
        dir.write("kioku-check/tree/stale.txt", "old");
        let target = dir.path().join("kioku-check/tree");
        let fake = Fake::new(&[]);
        export_index(&fake, dir.path(), &target).unwrap();
        assert!(!target.join("stale.txt").exists());
        assert!(target.is_dir());
        let expected = format!(
            "git checkout-index --all --force --prefix={}/",
            target.display()
        );
        assert_eq!(fake.calls(), vec![expected]);
    }

    #[test]
    fn a_git_failure_is_an_error() {
        let dir = TempDir::new();
        let target = dir.path().join("kioku-check/tree");
        let fake = Fake::new(&[("checkout-index", Some((128, "fatal: not a git repository")))]);
        let error = export_index(&fake, dir.path(), &target).unwrap_err();
        assert!(error.contains("not a git repository"), "{error}");
    }

    #[test]
    fn what_is_staged_is_exported_and_not_what_is_in_the_folder() {
        let dir = TempDir::new();
        let repo = dir.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| SystemRunner.run("git", args, &repo).unwrap();
        assert!(git(&["init", "-q"]).success());
        fs::write(repo.join("a.txt"), "staged\n").unwrap();
        fs::write(repo.join("b.txt"), "never staged\n").unwrap();
        assert!(git(&["add", "a.txt"]).success());
        fs::write(repo.join("a.txt"), "only in the folder\n").unwrap();
        let target = dir.path().join("kioku-check/tree");
        export_index(&SystemRunner, &repo, &target).unwrap();
        assert_eq!(
            fs::read_to_string(target.join("a.txt")).unwrap(),
            "staged\n"
        );
        assert!(!target.join("b.txt").exists());
    }
}
