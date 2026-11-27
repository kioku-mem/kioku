//! The `toolchain`, `manifest` and `lockfile` checks.

use crate::report::Outcome;
use crate::runner::Runner;
use crate::toml::Toml;
use crate::tree::Tree;
use std::path::Path;

fn read_toml(tree: &Tree, relative: &Path) -> Option<Toml> {
    let bytes = tree.read(relative).ok()?;
    Some(Toml::parse(&String::from_utf8_lossy(&bytes)))
}

/// The compiler channel is `stable` and nothing in the environment swaps the compiler.
#[must_use]
pub fn toolchain(tree: &Tree, env: &dyn Fn(&str) -> Option<String>) -> Outcome {
    let mut problems = Vec::new();
    match read_toml(tree, Path::new("rust-toolchain.toml")) {
        Some(toml) if toml.get("toolchain", "channel") == Some("\"stable\"") => {}
        Some(_) => problems.push("rust-toolchain.toml must set channel = \"stable\"".to_owned()),
        None => problems
            .push("rust-toolchain.toml is missing; it pins the channel to stable".to_owned()),
    }
    for name in ["RUSTC", "RUSTC_WRAPPER", "RUSTFLAGS"] {
        if env(name).is_some_and(|value| !value.is_empty()) {
            problems.push(format!(
                "environment variable {name} is set; unset it so the stable compiler runs as is"
            ));
        }
    }
    Outcome::from_problems("toolchain", problems)
}

fn root_problems(root: &Toml, problems: &mut Vec<String>) {
    if !root.has_section("workspace") {
        problems.push("Cargo.toml: the root must declare a [workspace]".to_owned());
    }
    if root.has_section("package") {
        problems.push(
            "Cargo.toml: the root is a virtual manifest; it has no [package] and no code"
                .to_owned(),
        );
    }
    if !root
        .get("workspace.lints.rust", "unsafe_code")
        .is_some_and(|value| value.contains("forbid"))
    {
        problems.push(
            "Cargo.toml: [workspace.lints.rust] must set unsafe_code = \"forbid\"".to_owned(),
        );
    }
    if root.get("profile.release", "overflow-checks") != Some("true") {
        problems.push("Cargo.toml: [profile.release] must set overflow-checks = true".to_owned());
    }
    for profile in ["dev", "test"] {
        for key in ["debug-assertions", "overflow-checks"] {
            if root.get(&format!("profile.{profile}"), key).is_some() {
                problems.push(format!(
                    "Cargo.toml: [profile.{profile}] must not override {key}"
                ));
            }
        }
    }
    if root.get("workspace.lints.clippy", "restriction").is_some() {
        problems.push(
            "Cargo.toml: enable restriction lints one by one, not the whole group".to_owned(),
        );
    }
}

/// The workspace manifest and the package manifests follow the repository rules.
#[must_use]
pub fn manifest(tree: &Tree) -> Outcome {
    let mut problems = Vec::new();
    match read_toml(tree, Path::new("Cargo.toml")) {
        Some(root) => root_problems(&root, &mut problems),
        None => problems.push("Cargo.toml is missing at the root".to_owned()),
    }
    for relative in tree.files() {
        let name = relative.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == "Cargo.toml" && relative != Path::new("Cargo.toml") {
            let inherits = read_toml(tree, relative)
                .is_some_and(|toml| toml.get("lints", "workspace") == Some("true"));
            if !inherits {
                problems.push(format!(
                    "{}: must inherit the workspace lints with `[lints] workspace = true`",
                    relative.display()
                ));
            }
        }
        if name == "rustfmt.toml" || name == ".rustfmt.toml" {
            problems.push(format!(
                "{}: the formatter runs with its default style; remove this file",
                relative.display()
            ));
        }
    }
    Outcome::from_problems("manifest", problems)
}

/// `Cargo.lock` exists, is tracked by git when there is a repository, and is up to date.
#[must_use]
pub fn lockfile(tree: &Tree, runner: &dyn Runner) -> Outcome {
    let root = tree.root();
    if !root.join("Cargo.lock").is_file() {
        return Outcome::fail(
            "lockfile",
            vec![
                "Cargo.lock is missing; it is committed so everyone builds the same versions"
                    .to_owned(),
            ],
        );
    }
    let mut problems = Vec::new();
    if root.join(".git").exists() {
        let tracked = runner.run("git", &["ls-files", "--error-unmatch", "Cargo.lock"], root);
        if !tracked.is_ok_and(|ran| ran.success()) {
            problems.push("Cargo.lock is not tracked by git; add it".to_owned());
        }
    }
    match runner.run(
        "cargo",
        &["metadata", "--locked", "--format-version", "1"],
        root,
    ) {
        Ok(ran) if ran.success() => {}
        Ok(ran) => {
            problems.push("Cargo.lock is out of date or cargo failed:".to_owned());
            problems.extend(ran.tail(10).into_iter().map(|line| format!("  {line}")));
        }
        Err(error) => problems.push(format!("could not start cargo: {error}")),
    }
    Outcome::from_problems("lockfile", problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::runner::fake::Fake;
    use crate::testutil::TempDir;

    const ROOT: &str = "[workspace]\nmembers = [\"crates/a\"]\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n\n[profile.release]\noverflow-checks = true\n";
    const MEMBER: &str = "[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n";

    fn project(root: &str, member: &str) -> TempDir {
        let dir = TempDir::new();
        dir.write("Cargo.toml", root);
        dir.write("crates/a/Cargo.toml", member);
        dir
    }

    fn manifest_of(root: &str, member: &str) -> Outcome {
        manifest(&project(root, member).tree())
    }

    fn no_env(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn a_stable_toolchain_file_passes() {
        let dir = TempDir::new();
        dir.write("rust-toolchain.toml", "[toolchain]\nchannel = \"stable\"\n");
        assert_eq!(toolchain(&dir.tree(), &no_env).status, Status::Ok);
    }

    #[test]
    fn another_channel_or_no_file_fails() {
        let dir = TempDir::new();
        assert_eq!(toolchain(&dir.tree(), &no_env).status, Status::Fail);
        for channel in ["nightly", "beta", "1.100.0"] {
            dir.write(
                "rust-toolchain.toml",
                &format!("[toolchain]\nchannel = \"{channel}\"\n"),
            );
            assert_eq!(
                toolchain(&dir.tree(), &no_env).status,
                Status::Fail,
                "{channel}"
            );
        }
    }

    #[test]
    fn variables_that_swap_the_compiler_fail() {
        let dir = TempDir::new();
        dir.write("rust-toolchain.toml", "[toolchain]\nchannel = \"stable\"\n");
        for name in ["RUSTC", "RUSTC_WRAPPER", "RUSTFLAGS"] {
            let env = |asked: &str| (asked == name).then(|| "x".to_owned());
            let out = toolchain(&dir.tree(), &env);
            assert_eq!(out.status, Status::Fail, "{name}");
            assert!(out.details.iter().any(|d| d.contains(name)));
        }
        assert_eq!(
            toolchain(&dir.tree(), &|_| Some(String::new())).status,
            Status::Ok
        );
    }

    #[test]
    fn a_valid_workspace_passes() {
        assert_eq!(manifest_of(ROOT, MEMBER).status, Status::Ok);
    }

    #[test]
    fn a_root_with_code_fails() {
        let root = format!("[package]\nname = \"root\"\n\n{ROOT}");
        assert_eq!(manifest_of(&root, MEMBER).status, Status::Fail);
    }

    #[test]
    fn unsafe_code_must_be_forbidden_in_the_workspace_lints() {
        let root = ROOT.replace("forbid", "warn");
        assert_eq!(manifest_of(&root, MEMBER).status, Status::Fail);
        let root = ROOT.replace("[workspace.lints.rust]\nunsafe_code = \"forbid\"\n\n", "");
        assert_eq!(manifest_of(&root, MEMBER).status, Status::Fail);
    }

    #[test]
    fn the_release_profile_keeps_overflow_checks() {
        assert_eq!(
            manifest_of(&ROOT.replace("true", "false"), MEMBER).status,
            Status::Fail
        );
        assert_eq!(
            manifest_of(
                &ROOT.replace("[profile.release]\noverflow-checks = true\n", ""),
                MEMBER
            )
            .status,
            Status::Fail
        );
    }

    #[test]
    fn dev_and_test_profiles_may_not_touch_the_built_in_checks() {
        for profile in ["dev", "test"] {
            for key in ["overflow-checks", "debug-assertions"] {
                let root = format!("{ROOT}\n[profile.{profile}]\n{key} = false\n");
                assert_eq!(
                    manifest_of(&root, MEMBER).status,
                    Status::Fail,
                    "{profile} {key}"
                );
            }
        }
        let root = format!("{ROOT}\n[profile.dev]\nopt-level = 1\n");
        assert_eq!(manifest_of(&root, MEMBER).status, Status::Ok);
    }

    #[test]
    fn a_package_must_inherit_the_workspace_lints() {
        let member = "[package]\nname = \"a\"\n";
        let out = manifest_of(ROOT, member);
        assert_eq!(out.status, Status::Fail);
        assert!(out.details[0].starts_with("crates/a/Cargo.toml"));
    }

    #[test]
    fn the_whole_restriction_group_may_not_be_switched_on() {
        let root =
            format!("{ROOT}\n[workspace.lints.clippy]\nrestriction = \"warn\"\npanic = \"deny\"\n");
        assert_eq!(manifest_of(&root, MEMBER).status, Status::Fail);
        let root = format!("{ROOT}\n[workspace.lints.clippy]\npanic = \"deny\"\n");
        assert_eq!(manifest_of(&root, MEMBER).status, Status::Ok);
    }

    #[test]
    fn a_formatter_config_that_changes_the_style_fails() {
        for name in ["rustfmt.toml", ".rustfmt.toml"] {
            let dir = project(ROOT, MEMBER);
            dir.write(name, "max_width = 120\n");
            assert_eq!(manifest(&dir.tree()).status, Status::Fail, "{name}");
        }
    }

    #[test]
    fn a_missing_lock_file_fails() {
        let dir = TempDir::new();
        assert_eq!(lockfile(&dir.tree(), &Fake::new(&[])).status, Status::Fail);
    }

    #[test]
    fn a_lock_file_that_is_up_to_date_passes() {
        let dir = TempDir::new();
        dir.write("Cargo.lock", "# lock\n");
        let fake = Fake::new(&[]);
        assert_eq!(lockfile(&dir.tree(), &fake).status, Status::Ok);
        assert!(fake.calls().iter().any(|c| c.contains("metadata --locked")));
    }

    #[test]
    fn a_lock_file_that_is_out_of_date_fails() {
        let dir = TempDir::new();
        dir.write("Cargo.lock", "# lock\n");
        let fake = Fake::new(&[(
            "metadata",
            Some((101, "error: the lock file needs to be updated")),
        )]);
        let out = lockfile(&dir.tree(), &fake);
        assert_eq!(out.status, Status::Fail);
        assert!(
            out.details
                .iter()
                .any(|d| d.contains("needs to be updated"))
        );
    }

    #[test]
    fn in_a_repository_the_lock_file_must_be_tracked() {
        let dir = TempDir::new();
        dir.write("Cargo.lock", "# lock\n");
        dir.write(".git/HEAD", "ref: refs/heads/main\n");
        let untracked = Fake::new(&[("ls-files --error-unmatch", Some((1, "error: pathspec")))]);
        assert_eq!(lockfile(&dir.tree(), &untracked).status, Status::Fail);
        assert_eq!(lockfile(&dir.tree(), &Fake::new(&[])).status, Status::Ok);
    }
}
