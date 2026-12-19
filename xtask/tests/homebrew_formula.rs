//! `packaging/homebrew/formula.sh` writes the Homebrew formula of one version from its template: each package of the
//! version has its address and the sum that checksums.txt gives it, and a package with no sum writes nothing.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MACOS: &str = "kioku-macos-universal.tar.gz";
const X86_64: &str = "kioku-linux-x86_64.tar.gz";
const AARCH64: &str = "kioku-linux-aarch64.tar.gz";

/// A folder that is removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> std::io::Result<Self> {
        let dir = std::env::temp_dir().join(format!("kioku-formula-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// A sum of 64 hexadecimal digits made of one digit.
fn sum(digit: char) -> String {
    std::iter::repeat_n(digit, 64).collect()
}

/// Runs the script with `version`, `repository` and a checksums.txt that holds `lines`.
fn formula(
    scratch: &Scratch,
    version: &str,
    repository: &str,
    lines: &[(String, &str)],
) -> std::io::Result<Output> {
    let sums = scratch.0.join("checksums.txt");
    let mut text = String::new();
    for (digits, name) in lines {
        text.push_str(digits);
        text.push_str("  ");
        text.push_str(name);
        text.push('\n');
    }
    std::fs::write(&sums, text)?;
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("packaging")
        .join("homebrew")
        .join("formula.sh");
    Command::new("sh")
        .arg(script)
        .arg(version)
        .arg(repository)
        .arg(&sums)
        .output()
}

#[test]
fn each_package_gets_its_address_and_its_sum() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::new("good")?;
    let lines = [(sum('a'), MACOS), (sum('b'), X86_64), (sum('c'), AARCH64)];
    let out = formula(&scratch, "1.2.3", "example/kioku", &lines)?;
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout)?;
    let words: Vec<&str> = text.lines().map(str::trim).collect();
    assert!(words.contains(&"class Kioku < Formula"), "{text}");
    assert!(words.contains(&"version \"1.2.3\""), "{text}");
    assert!(
        words.contains(&"homepage \"https://github.com/example/kioku\""),
        "{text}"
    );
    for (digits, name) in &lines {
        let url =
            format!("url \"https://github.com/example/kioku/releases/download/v1.2.3/{name}\"");
        let at = words.iter().position(|line| *line == url);
        let next = at.and_then(|at| words.get(at.saturating_add(1)));
        assert_eq!(
            next,
            Some(&format!("sha256 \"{digits}\"").as_str()),
            "{name}: {text}"
        );
    }
    assert!(!text.contains("{{"), "{text}");
    Ok(())
}

#[test]
fn a_package_with_no_sum_or_a_strange_value_writes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = Scratch::new("bad")?;
    let without_arm = [(sum('a'), MACOS), (sum('b'), X86_64)];
    let out = formula(&scratch, "1.2.3", "example/kioku", &without_arm)?;
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(String::from_utf8(out.stderr)?.contains(AARCH64));
    let not_hex = [(sum('a'), MACOS), (sum('b'), X86_64), (sum('g'), AARCH64)];
    let out = formula(&scratch, "1.2.3", "example/kioku", &not_hex)?;
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let all = [(sum('a'), MACOS), (sum('b'), X86_64), (sum('c'), AARCH64)];
    for (version, repository) in [
        ("1.2.3\"", "example/kioku"),
        ("1.2.3", "example/kio\"ku"),
        ("1.2.3", "kioku"),
    ] {
        let out = formula(&scratch, version, repository, &all)?;
        assert_eq!(
            out.status.code(),
            Some(1),
            "{version} {repository}: {out:?}"
        );
        assert!(out.stdout.is_empty(), "{version} {repository}: {out:?}");
    }
    Ok(())
}
