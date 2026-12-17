//! The `dist` command: builds the executables that are handed out for a target that needs no system library, without the
//! paths of the machine that built them, and checks what it built before it says it is done.

use crate::dist_check::{cycle, inspect, lacking, target_for};
use crate::report::{Outcome, Status};
use crate::runner::Runner;
use crate::tools::gate;
use std::path::{Path, PathBuf};

/// Where each kind of build path is mapped to inside the executable.
const ROOT_NAME: &str = "/kioku";
const TARGET_NAME: &str = "/target";
const CARGO_NAME: &str = "/cargo";
const SYSROOT_NAME: &str = "/rustc";

/// The executables that are handed out.
const PROGRAMS: [&str; 2] = ["kioku", "kioku-mcp"];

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

/// The folders of the build machine and the fixed name each one is mapped to.
fn prefixes(
    runner: &dyn Runner,
    root: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    target: &Path,
) -> Vec<(PathBuf, &'static str)> {
    let mut found = vec![
        (root.to_path_buf(), ROOT_NAME),
        (target.to_path_buf(), TARGET_NAME),
    ];
    let cargo_home = env("CARGO_HOME")
        .map(|dir| absolute(root, &dir))
        .or_else(|| env("HOME").map(|home| Path::new(&home).join(".cargo")));
    found.extend(cargo_home.map(|dir| (dir, CARGO_NAME)));
    let sysroot = runner
        .run("rustc", &["--print", "sysroot"], root)
        .ok()
        .filter(crate::runner::Ran::success)
        .map(|ran| PathBuf::from(ran.output.trim()));
    found.extend(sysroot.map(|dir| (dir, SYSROOT_NAME)));
    found
}

/// What must not be written in an executable: the mapped folders and the folder of the person who builds. The compiler
/// folder counts through its `lib/rustlib` only, because the folder of a system package (`/usr`) is also in text that
/// belongs to the program.
fn hidden(prefixes: &[(PathBuf, &str)], env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = prefixes
        .iter()
        .map(|(dir, name)| {
            if *name == SYSROOT_NAME {
                dir.join("lib").join("rustlib")
            } else {
                dir.clone()
            }
        })
        .collect();
    found.extend(env("HOME").map(PathBuf::from));
    found
}

/// Looks at what was built: static, free of build paths, and able to run a new house.
fn check(
    runner: &dyn Runner,
    env: &dyn Fn(&str) -> Option<String>,
    target: &Path,
    triple: &str,
    prefixes: &[(PathBuf, &str)],
) -> Outcome {
    let release = target.join(triple).join("release");
    let hidden = hidden(prefixes, env);
    let mut problems: Vec<String> = PROGRAMS
        .iter()
        .flat_map(|name| inspect(name, &release.join(name), &hidden))
        .collect();
    if problems.is_empty() {
        problems.extend(cycle(runner, env("PATH"), &release).err());
    }
    let mut outcome = Outcome::ok("dist");
    if problems.is_empty() {
        for name in PROGRAMS {
            outcome = outcome.with_detail(&format!("{name}: {}", release.join(name).display()));
        }
    }
    outcome.with_problems(problems)
}

/// Builds the release executables of the command line program and of the server for the target without the system C
/// library of the processor of this machine, with every path of the build machine mapped away, and checks them.
#[must_use]
pub fn dist(runner: &dyn Runner, root: &Path, env: &dyn Fn(&str) -> Option<String>) -> Outcome {
    dist_on(runner, root, env, std::env::consts::ARCH)
}

/// What `dist` does on a machine whose processor is `arch`.
#[must_use]
pub fn dist_on(
    runner: &dyn Runner,
    root: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    arch: &str,
) -> Outcome {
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
    let Some(triple) = target_for(arch) else {
        return Outcome::fail(
            "dist",
            vec![format!(
                "no static executable is built for the processor {arch}: only for x86_64 and aarch64"
            )],
        );
    };
    if let Some(line) = lacking(runner, root, triple) {
        return Outcome::fail("dist", vec![line]);
    }
    let target =
        env("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |dir| absolute(root, &dir));
    let prefixes = prefixes(runner, root, env, &target);
    let Some(config) = rustflags_config(&prefixes) else {
        return Outcome::fail(
            "dist",
            vec!["a build path holds a control character".to_owned()],
        );
    };
    let built = gate(
        "dist",
        runner,
        root,
        "cargo",
        &[
            "build",
            "--release",
            "--locked",
            "--target",
            triple,
            "--package",
            "kioku-cli",
            "--package",
            "kioku-mcp",
            "--config",
            &config,
        ],
    );
    if built.status == Status::Ok {
        check(runner, env, &target, triple, &prefixes)
    } else {
        built
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::fake::{Answer, Fake};
    use crate::testutil::{TempDir, static_elf};

    const X86: &str = "x86_64-unknown-linux-musl";

    fn env_with<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    /// A machine that has what the build needs and finds what `save` kept, except where `extra` says otherwise.
    fn machine(extra: &[(&'static str, Answer)]) -> Fake {
        let mut rules = extra.to_vec();
        rules.push(("target-libdir", Some((0, "/\n"))));
        rules.push(("search", Some((0, "Static check marker\n"))));
        Fake::new(&rules)
    }

    /// Both executables, static, where the build leaves them under `target` of `dir`.
    fn built(dir: &TempDir, triple: &str) {
        for name in PROGRAMS {
            dir.write_bytes(&format!("target/{triple}/release/{name}"), &static_elf());
        }
    }

    #[test]
    fn every_build_path_is_mapped_in_the_build_command_and_each_program_is_said() {
        let dir = TempDir::new();
        built(&dir, X86);
        let target = dir.path().join("target");
        let target_text = target.to_string_lossy();
        let fake = machine(&[("rustc --print sysroot", Some((0, "/sys/root\n")))]);
        let pairs = [
            ("CARGO_HOME", "/cargo-home"),
            ("CARGO_TARGET_DIR", &*target_text),
        ];
        let env = env_with(&pairs);
        let outcome = dist_on(&fake, Path::new("/work/repo"), &env, "x86_64");
        assert_eq!(outcome.status, Status::Ok, "{outcome:?}");
        let calls = fake.calls();
        let build = calls
            .iter()
            .find(|call| call.starts_with("cargo build"))
            .cloned()
            .unwrap_or_default();
        assert!(build.starts_with(
            "cargo build --release --locked --target x86_64-unknown-linux-musl --package kioku-cli --package kioku-mcp --config "
        ));
        for part in [
            "--remap-path-prefix=/work/repo=/kioku".to_owned(),
            format!("--remap-path-prefix={target_text}=/target"),
            "--remap-path-prefix=/cargo-home=/cargo".to_owned(),
            "--remap-path-prefix=/sys/root=/rustc".to_owned(),
        ] {
            assert!(build.contains(&part), "missing {part} in {build}");
        }
        for name in PROGRAMS {
            let line = format!("{name}: {target_text}/{X86}/release/{name}");
            assert!(outcome.details.contains(&line), "{:?}", outcome.details);
        }
        let ran: Vec<&String> = calls
            .iter()
            .filter(|call| call.starts_with("env -i"))
            .collect();
        assert!(
            ran.iter()
                .any(|call| call.ends_with(" admin init --owner owner")),
            "{ran:?}"
        );
        assert!(
            ran.iter().any(|call| call.ends_with("kioku-mcp")),
            "{ran:?}"
        );
    }

    #[test]
    fn the_default_cargo_home_is_taken_from_the_home_folder() {
        let dir = TempDir::new();
        built(&dir, X86);
        let fake = machine(&[]);
        let env = env_with(&[("HOME", "/users/x")]);
        let outcome = dist_on(&fake, dir.path(), &env, "x86_64");
        assert_eq!(outcome.status, Status::Ok, "{outcome:?}");
        let calls = fake.calls();
        let build = calls
            .iter()
            .find(|call| call.starts_with("cargo build"))
            .cloned()
            .unwrap_or_default();
        assert!(
            build.contains("--remap-path-prefix=/users/x/.cargo=/cargo"),
            "{build}"
        );
        let target = format!(
            "--remap-path-prefix={}/target=/target",
            dir.path().display()
        );
        assert!(build.contains(&target), "{build}");
    }

    #[test]
    fn a_failed_build_or_a_search_that_finds_nothing_fails_the_command() {
        let dir = TempDir::new();
        built(&dir, X86);
        let broken = machine(&[("cargo build", Some((101, "error: boom")))]);
        let outcome = dist_on(&broken, dir.path(), &env_with(&[]), "x86_64");
        assert_eq!(outcome.status, Status::Fail);
        let blind = machine(&[("search", Some((0, "nothing found\n")))]);
        let outcome = dist_on(&blind, dir.path(), &env_with(&[]), "x86_64");
        assert_eq!(outcome.status, Status::Fail);
        assert!(
            outcome
                .details
                .iter()
                .any(|line| line.starts_with("kioku search")),
            "{outcome:?}"
        );
    }

    #[test]
    fn an_arm_machine_builds_for_the_arm_target_and_another_processor_is_refused() {
        let arm = "aarch64-unknown-linux-musl";
        let dir = TempDir::new();
        built(&dir, arm);
        let fake = machine(&[]);
        let outcome = dist_on(&fake, dir.path(), &env_with(&[]), "aarch64");
        assert_eq!(outcome.status, Status::Ok, "{outcome:?}");
        let calls = fake.calls();
        assert!(
            calls
                .iter()
                .any(|call| call.ends_with(&format!("target-libdir --target {arm}"))),
            "{calls:?}"
        );
        assert!(
            calls
                .iter()
                .any(|call| call
                    .starts_with(&format!("cargo build --release --locked --target {arm} "))),
            "{calls:?}"
        );
        let line = format!("kioku: {}/target/{arm}/release/kioku", dir.path().display());
        assert!(outcome.details.contains(&line), "{:?}", outcome.details);
        let other = Fake::new(&[]);
        let outcome = dist_on(&other, dir.path(), &env_with(&[]), "riscv64");
        assert_eq!(outcome.status, Status::Fail);
        assert!(
            outcome.details.iter().any(|line| line.contains("riscv64")),
            "{outcome:?}"
        );
        assert!(other.calls().is_empty());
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
