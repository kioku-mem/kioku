//! The `dist` command: builds the executables that are handed out (the terminal program and the server), without the paths
//! of the machine that built them.

use crate::report::Outcome;
use crate::runner::Runner;
use crate::tools::gate;
use std::path::{Path, PathBuf};

/// Where each kind of build path is mapped to inside the executable.
const ROOT_NAME: &str = "/kioku";
const TARGET_NAME: &str = "/target";
const CARGO_NAME: &str = "/cargo";
const SYSROOT_NAME: &str = "/rustc";

/// A string in TOML basic form: quotes and backslashes are escaped and control characters are refused.
fn toml_string(text: &str) -> Option<String> {
    if text.chars().any(char::is_control) {
        return None;
    }
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    Some(format!("\"{escaped}\""))
}

/// The value of `build.rustflags` that maps every build path to a fixed name.
#[must_use]
pub fn rustflags_config(prefixes: &[(PathBuf, &str)]) -> Option<String> {
    let mut flags = Vec::new();
    for (from, to) in prefixes {
        let flag = format!("--remap-path-prefix={}={to}", from.display());
        flags.push(toml_string(&flag)?);
    }
    Some(format!("build.rustflags=[{}]", flags.join(", ")))
}

fn absolute(root: &Path, path: &str) -> PathBuf {
    root.join(path)
}

/// Builds the release executables of the command line program and of the server with every path of the build machine
/// mapped away.
#[must_use]
pub fn dist(runner: &dyn Runner, root: &Path, env: &dyn Fn(&str) -> Option<String>) -> Outcome {
    for name in ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"] {
        if env(name).is_some_and(|value| !value.is_empty()) {
            return Outcome::fail(
                "dist",
                vec![format!(
                    "environment variable {name} is set; unset it so the path mapping is not overridden"
                )],
            );
        }
    }
    let mut prefixes = vec![(root.to_path_buf(), ROOT_NAME)];
    let target =
        env("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |dir| absolute(root, &dir));
    prefixes.push((target, TARGET_NAME));
    let cargo_home = env("CARGO_HOME")
        .map(|dir| absolute(root, &dir))
        .or_else(|| env("HOME").map(|home| Path::new(&home).join(".cargo")));
    prefixes.extend(cargo_home.map(|dir| (dir, CARGO_NAME)));
    let sysroot = runner
        .run("rustc", &["--print", "sysroot"], root)
        .ok()
        .filter(crate::runner::Ran::success)
        .map(|ran| PathBuf::from(ran.output.trim()));
    prefixes.extend(sysroot.map(|dir| (dir, SYSROOT_NAME)));
    let Some(config) = rustflags_config(&prefixes) else {
        return Outcome::fail(
            "dist",
            vec!["a build path holds a control character".to_owned()],
        );
    };
    gate(
        "dist",
        runner,
        root,
        "cargo",
        &[
            "build",
            "--release",
            "--locked",
            "--package",
            "kioku-cli",
            "--package",
            "kioku-mcp",
            "--config",
            &config,
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::runner::fake::Fake;

    fn env_with<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn every_build_path_is_mapped_in_the_build_command() {
        let fake = Fake::new(&[("rustc --print sysroot", Some((0, "/sys/root\n")))]);
        let env = env_with(&[("CARGO_HOME", "/cargo-home"), ("CARGO_TARGET_DIR", "/out")]);
        let outcome = dist(&fake, Path::new("/work/repo"), &env);
        assert_eq!(outcome.status, Status::Ok);
        let calls = fake.calls();
        let build = calls.last().cloned().unwrap_or_default();
        assert!(build.starts_with(
            "cargo build --release --locked --package kioku-cli --package kioku-mcp --config "
        ));
        for part in [
            "--remap-path-prefix=/work/repo=/kioku",
            "--remap-path-prefix=/out=/target",
            "--remap-path-prefix=/cargo-home=/cargo",
            "--remap-path-prefix=/sys/root=/rustc",
        ] {
            assert!(build.contains(part), "missing {part} in {build}");
        }
    }

    #[test]
    fn the_default_cargo_home_is_taken_from_the_home_folder() {
        let fake = Fake::new(&[]);
        let env = env_with(&[("HOME", "/users/x")]);
        let outcome = dist(&fake, Path::new("/work/repo"), &env);
        assert_eq!(outcome.status, Status::Ok);
        let calls = fake.calls();
        let build = calls.last().cloned().unwrap_or_default();
        assert!(
            build.contains("--remap-path-prefix=/users/x/.cargo=/cargo"),
            "{build}"
        );
        assert!(
            build.contains("--remap-path-prefix=/work/repo/target=/target"),
            "{build}"
        );
    }

    #[test]
    fn a_failed_build_fails_the_command() {
        let fake = Fake::new(&[("cargo build", Some((101, "error: boom")))]);
        let outcome = dist(&fake, Path::new("/work/repo"), &env_with(&[]));
        assert_eq!(outcome.status, Status::Fail);
    }

    #[test]
    fn flags_in_the_environment_would_override_the_mapping() {
        let fake = Fake::new(&[]);
        let outcome = dist(
            &fake,
            Path::new("/w"),
            &env_with(&[("RUSTFLAGS", "-C debuginfo=0")]),
        );
        assert_eq!(outcome.status, Status::Fail);
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn quotes_in_a_path_are_escaped_and_control_characters_refused() {
        let quoted = rustflags_config(&[(PathBuf::from("/a\"b"), "/x")]);
        assert!(quoted.is_some_and(|text| text.contains("\\\"")));
        assert!(rustflags_config(&[(PathBuf::from("/a\nb"), "/x")]).is_none());
    }
}
