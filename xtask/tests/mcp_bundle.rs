//! `packaging/mcp-registry/bundle.sh` packs the server of one version for the MCP registry: the bundle holds the server of
//! each system, `server.json` carries the sum of that bundle, and an archive that is not the one of checksums.txt
//! writes nothing.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// A folder that is removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> std::io::Result<Self> {
        let dir = std::env::temp_dir().join(format!("kioku-bundle-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Runs a line of `sh` in `dir` and gives what it wrote.
fn sh(dir: &Path, line: &str) -> Result<String, Box<dyn std::error::Error>> {
    let out = Command::new("sh")
        .args(["-euc", line])
        .current_dir(dir)
        .output()?;
    if !out.status.success() {
        return Err(format!("{line}: {out:?}").into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

/// Puts in `dir/release` the three archives that the bundle takes and their checksums.txt.
fn release(dir: &Path) -> Outcome {
    sh(
        dir,
        "mkdir release files && cd files
         echo linux > kioku-mcp && tar czf ../release/kioku-linux-x86_64.tar.gz kioku-mcp
         echo macos > kioku-mcp && tar czf ../release/kioku-macos-universal.tar.gz kioku-mcp
         echo windows > kioku-mcp.exe && zip -q ../release/kioku-windows-x86_64.zip kioku-mcp.exe
         cd ../release && sha256sum kioku-* > checksums.txt",
    )?;
    Ok(())
}

fn bundle(dir: &Path, version: &str, repository: &str, to: &str) -> std::io::Result<Output> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("packaging")
        .join("mcp-registry")
        .join("bundle.sh");
    Command::new("sh")
        .arg(script)
        .args([version, repository, "release", to])
        .current_dir(dir)
        .output()
}

#[test]
fn the_bundle_holds_each_server_and_server_json_its_sum() -> Outcome {
    let scratch = Scratch::new("good")?;
    let dir = scratch.0.as_path();
    release(dir)?;
    let out = bundle(dir, "1.2.3", "example/kioku", "out")?;
    assert!(out.status.success(), "{out:?}");
    for (name, text) in [
        ("kioku-mcp-linux", "linux\n"),
        ("kioku-mcp-darwin", "macos\n"),
        ("kioku-mcp-win32.exe", "windows\n"),
    ] {
        let line = format!("unzip -p out/kioku-1.2.3.mcpb server/{name}");
        assert_eq!(sh(dir, &line)?, text, "{name}");
    }
    let manifest = sh(dir, "unzip -p out/kioku-1.2.3.mcpb manifest.json")?;
    assert!(manifest.contains("\"version\": \"1.2.3\""), "{manifest}");
    // The server refuses every call without these two.
    assert!(manifest.contains("\"KIOKU_AGENT\""), "{manifest}");
    assert!(manifest.contains("\"KIOKU_HOME\""), "{manifest}");
    let server = std::fs::read_to_string(dir.join("out").join("server.json"))?;
    let sum = sh(dir, "sha256sum < out/kioku-1.2.3.mcpb | cut -c1-64")?;
    for part in [
        "\"name\": \"io.github.example/kioku\"".to_owned(),
        "\"version\": \"1.2.3\"".to_owned(),
        format!("\"fileSha256\": \"{}\"", sum.trim()),
        "https://github.com/example/kioku/releases/download/v1.2.3/kioku-1.2.3.mcpb".to_owned(),
    ] {
        assert!(server.contains(&part), "{part}: {server}");
    }
    for text in [&manifest, &server] {
        assert!(!text.contains("{{"), "{text}");
    }
    Ok(())
}

#[test]
fn the_same_release_gives_the_same_bundle() -> Outcome {
    let scratch = Scratch::new("same")?;
    let dir = scratch.0.as_path();
    release(dir)?;
    let one = bundle(dir, "1.2.3", "example/kioku", "one")?;
    assert!(one.status.success(), "{one:?}");
    // A zip keeps its times in steps of two seconds.
    sh(dir, "sleep 2")?;
    let two = bundle(dir, "1.2.3", "example/kioku", "two")?;
    assert!(two.status.success(), "{two:?}");
    sh(dir, "cmp one/kioku-1.2.3.mcpb two/kioku-1.2.3.mcpb")?;
    Ok(())
}

#[test]
fn the_description_fits_in_the_registry() -> Outcome {
    let template = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("packaging")
        .join("mcp-registry")
        .join("server.json.in");
    let text = std::fs::read_to_string(template)?;
    let description = text
        .lines()
        .find_map(|line| line.strip_prefix("  \"description\": \""))
        .and_then(|rest| rest.strip_suffix("\","))
        .ok_or("no description")?;
    assert!(description.len() <= 100, "{}", description.len());
    Ok(())
}

#[test]
fn an_archive_with_another_sum_or_a_strange_value_writes_nothing() -> Outcome {
    let scratch = Scratch::new("bad")?;
    let dir = scratch.0.as_path();
    release(dir)?;
    for (version, repository) in [
        ("1.2.3\"", "example/kioku"),
        ("1.2.3", "example/kio\"ku"),
        ("1.2.3", "kioku"),
    ] {
        let out = bundle(dir, version, repository, "out")?;
        assert_eq!(
            out.status.code(),
            Some(1),
            "{version} {repository}: {out:?}"
        );
        assert!(!dir.join("out").exists(), "{version} {repository}");
    }
    sh(dir, "echo other >> release/kioku-macos-universal.tar.gz")?;
    let out = bundle(dir, "1.2.3", "example/kioku", "out")?;
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8(out.stderr)?.contains("kioku-macos-universal.tar.gz"));
    assert!(!dir.join("out").exists());
    Ok(())
}
