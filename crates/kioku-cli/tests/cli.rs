//! Tests that run the `kioku` executable from the outside.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

type TestResult = Result<(), Box<dyn Error>>;

static NEXT: AtomicU32 = AtomicU32::new(0);

struct Blank(PathBuf);

impl Blank {
    fn new() -> Result<Self, Box<dyn Error>> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("kioku-cli-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Blank {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn kioku(args: &[&str], home: &Path) -> Result<Output, Box<dyn Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_kioku"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        .current_dir(home)
        .output()?;
    Ok(output)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn version_prints_name_and_version() -> TestResult {
    let home = Blank::new()?;
    let output = kioku(&["--version"], home.path())?;
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!("kioku {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(text(&output.stderr), "");
    Ok(())
}

#[test]
fn unknown_argument_is_an_error_with_status_2() -> TestResult {
    let home = Blank::new()?;
    let output = kioku(&["--frobnicate"], home.path())?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");
    assert!(text(&output.stderr).contains("--frobnicate"));
    Ok(())
}

#[test]
fn no_argument_is_an_error_with_status_2() -> TestResult {
    let home = Blank::new()?;
    let output = kioku(&[], home.path())?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");
    assert_ne!(text(&output.stderr), "");
    Ok(())
}

#[test]
fn extra_argument_after_version_is_an_error_with_status_2() -> TestResult {
    let home = Blank::new()?;
    let output = kioku(&["--version", "extra"], home.path())?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(text(&output.stdout), "");
    Ok(())
}

#[test]
fn runs_in_a_blank_home_with_an_empty_environment_and_leaves_no_files() -> TestResult {
    let home = Blank::new()?;
    let output = kioku(&["--version"], home.path())?;
    assert!(output.status.success());
    assert_eq!(std::fs::read_dir(home.path())?.count(), 0);
    Ok(())
}

#[test]
fn another_user_and_home_give_the_same_answer() -> TestResult {
    let first = Blank::new()?;
    let second = Blank::new()?;
    let a = Command::new(env!("CARGO_BIN_EXE_kioku"))
        .arg("--version")
        .env_clear()
        .env("HOME", first.path())
        .env("USER", "alice")
        .output()?;
    let b = Command::new(env!("CARGO_BIN_EXE_kioku"))
        .arg("--version")
        .env_clear()
        .env("HOME", second.path())
        .env("USER", "bob")
        .output()?;
    assert!(a.status.success());
    assert_eq!(a.stdout, b.stdout);
    assert!(text(&a.stdout).starts_with("kioku "));
    assert_eq!(std::fs::read_dir(first.path())?.count(), 0);
    assert_eq!(std::fs::read_dir(second.path())?.count(), 0);
    Ok(())
}
