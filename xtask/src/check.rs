//! Runs the checks and prints what each one found.

use crate::report::{Outcome, Status, render};
use crate::runner::{Runner, SystemRunner};
use crate::tree::Tree;
use crate::{deps, dist, message, private, source, stage, text, tools, workspace};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

/// What the checks need from the outside world.
pub struct Context<'a> {
    /// The workspace root.
    pub root: &'a Path,
    /// How outside programs are run.
    pub runner: &'a dyn Runner,
    /// Looks up an environment variable.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// Whether to color the output.
    pub color: bool,
}

const USAGE: &str = "usage: cargo xtask check | check-message <file> | stage <folder> | dist";

/// Rules that no program can verify; they are listed on every run so a reviewer reads them.
fn review() -> Outcome {
    Outcome::warn(
        "review",
        [
            "read the diff of every automatic fix (clippy --fix, cargo fix) before accepting it",
            "keep main small enough to verify by reading it",
            "audit code you do not trust through its Cargo.lock only, without running cargo inside it",
        ]
        .map(str::to_owned)
        .to_vec(),
    )
}

/// Runs every check, handing each result to `emit` as soon as it is known.
pub fn run_all(ctx: &Context, emit: &mut dyn FnMut(Outcome)) {
    let tree = match Tree::load(ctx.root, ctx.runner) {
        Ok(tree) => tree,
        Err(error) => {
            emit(Outcome::fail(
                "tree",
                vec![format!("cannot list the files: {error}")],
            ));
            return;
        }
    };
    let setup = private::setup(private::declared(ctx.env, ctx.runner, ctx.root));
    emit(workspace::toolchain(&tree, ctx.env));
    emit(workspace::manifest(&tree));
    emit(workspace::lockfile(&tree, ctx.runner));
    emit(tools::format(ctx.runner, ctx.root));
    emit(tools::lint(ctx.runner, ctx.root));
    emit(tools::tests(ctx.runner, ctx.root));
    emit(tools::advisories(ctx.runner, ctx.root));
    emit(tools::deny(ctx.runner, ctx.root).with_problems(deps::doc_problems(&tree)));
    emit(tools::outdated(
        ctx.runner,
        ctx.root,
        !deps::direct(&tree).is_empty(),
    ));
    for outcome in private::check(&tree, &setup) {
        emit(outcome);
    }
    emit(text::ascii(&tree));
    emit(text::size(&tree));
    emit(source::cheats(&tree));
    emit(source::main_thin(&tree));
    emit(review());
}

/// Runs the message check on a commit message file.
pub fn run_message(ctx: &Context, file: &Path, emit: &mut dyn FnMut(Outcome)) {
    match std::fs::read(file) {
        Ok(bytes) => {
            let setup = private::setup(private::declared(ctx.env, ctx.runner, ctx.root));
            for outcome in message::check(&String::from_utf8_lossy(&bytes), &setup) {
                emit(outcome);
            }
        }
        Err(error) => emit(Outcome::fail(
            "message",
            vec![format!("cannot read the message file: {error}")],
        )),
    }
}

/// Runs the command that writes the staged content to a scratch folder.
pub fn run_stage(ctx: &Context, folder: &Path, emit: &mut dyn FnMut(Outcome)) {
    if let Err(problem) = stage::export_index(ctx.runner, ctx.root, folder) {
        emit(Outcome::fail("stage", vec![problem]));
    }
}

/// Runs a command (`check`, `check-message <file>` or `stage <folder>`) and returns the exit status.
pub fn dispatch(args: &[String], ctx: &Context, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut failed = false;
    let mut broken = false;
    let mut emit = |outcome: Outcome| {
        failed |= outcome.status == Status::Fail;
        broken |= out
            .write_all(render(&outcome, ctx.color).as_bytes())
            .is_err();
    };
    match args {
        [command] if command == "check" => {
            run_all(ctx, &mut emit);
        }
        [command] if command == "dist" => {
            emit(dist::dist(ctx.runner, ctx.root, ctx.env));
        }
        [command, file] if command == "check-message" => {
            run_message(ctx, Path::new(file), &mut emit);
        }
        [command, folder] if command == "stage" => {
            run_stage(ctx, Path::new(folder), &mut emit);
        }
        _ => {
            return if writeln!(err, "{USAGE}").is_ok() {
                2
            } else {
                1
            };
        }
    }
    u8::from(failed || broken)
}

/// The nearest folder above `start` (or `start` itself) that holds a Cargo workspace.
#[must_use]
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| {
            std::fs::read_to_string(dir.join("Cargo.toml"))
                .is_ok_and(|text| text.contains("[workspace]"))
        })
        .map(Path::to_path_buf)
}

/// The entry point used by `main`: sets up the real environment and runs `args`.
#[must_use]
pub fn cli(args: &[String]) -> u8 {
    let mut err = std::io::stderr();
    let Some(root) = std::env::current_dir().ok().and_then(|dir| find_root(&dir)) else {
        return if writeln!(err, "no Cargo workspace found from the current folder").is_ok() {
            2
        } else {
            1
        };
    };
    let stdout = std::io::stdout();
    let color = stdout.is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let env = |name: &str| std::env::var(name).ok();
    let ctx = Context {
        root: &root,
        runner: &SystemRunner,
        env: &env,
        color,
    };
    dispatch(args, &ctx, &mut stdout.lock(), &mut err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::fake::Fake;
    use crate::testutil::TempDir;

    fn project() -> TempDir {
        let dir = TempDir::new();
        dir.write("Cargo.toml", "[workspace]\nmembers = [\"crates/a\"]\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n\n[profile.release]\noverflow-checks = true\n");
        dir.write(
            "crates/a/Cargo.toml",
            "[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n",
        );
        dir.write("crates/a/src/lib.rs", "//! Docs.\n");
        dir.write("rust-toolchain.toml", "[toolchain]\nchannel = \"stable\"\n");
        dir.write("Cargo.lock", "# lock\n");
        dir.write("DEPENDENCIES.md", "# Dependencies\n\nNone.\n");
        dir
    }

    fn list_off(name: &str) -> Option<String> {
        (name == "KIOKU_PRIVATE_TERMS").then(|| "none".to_owned())
    }

    fn command(dir: &TempDir, fake: &Fake, args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let ctx = Context {
            root: dir.path(),
            runner: fake,
            env: &list_off,
            color: false,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = dispatch(&args, &ctx, &mut out, &mut err);
        (
            status,
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&err).into_owned(),
        )
    }

    #[test]
    fn check_prints_a_line_for_every_required_id_and_exits_0() {
        let (status, out, _) = command(&project(), &Fake::new(&[]), &["check"]);
        assert_eq!(status, 0, "{out}");
        for id in [
            "format",
            "lint",
            "tests",
            "advisories",
            "deny",
            "private",
            "ascii",
            "size",
        ] {
            assert!(
                out.lines().any(|l| l == format!("ok {id}")),
                "missing ok {id} in:\n{out}"
            );
        }
        assert!(out.lines().any(|l| l.starts_with("skip private-list")));
        assert!(!out.contains('\u{1b}'));
    }

    #[test]
    fn check_keeps_going_after_a_failure_and_exits_1() {
        let dir = project();
        let path = ["/", "home", "/", "alice"].concat();
        dir.write("crates/a/notes.txt", &format!("{path}\n"));
        let fake = Fake::new(&[("fmt", Some((1, "Diff in a.rs")))]);
        let (status, out, _) = command(&dir, &fake, &["check"]);
        assert_eq!(status, 1);
        assert!(out.lines().any(|l| l == "FAIL format"));
        assert!(out.lines().any(|l| l == "FAIL private"));
        assert!(
            out.lines().any(|l| l == "ok lint"),
            "later checks still ran:\n{out}"
        );
        assert!(out.contains("Diff in a.rs"));
    }

    #[test]
    fn a_dependency_missing_from_the_paper_fails_under_deny() {
        let dir = project();
        dir.write("crates/a/Cargo.toml", "[package]\nname = \"a\"\n\n[dependencies]\ntime = \"=0.1.45\"\n\n[lints]\nworkspace = true\n");
        let (status, out, _) = command(&dir, &Fake::new(&[]), &["check"]);
        assert_eq!(status, 1);
        assert!(out.lines().any(|l| l == "FAIL deny"), "{out}");
        assert!(out.contains("`time`"));
    }

    #[test]
    fn check_message_says_ok_or_fails_for_the_message_file() {
        let dir = project();
        dir.write("msg-ok", "Add a probe\n");
        let trailer = ["Co-Authored", "-By: Someone <someone@example.com>"].concat();
        dir.write("msg-bad", &format!("Add a probe\n\n{trailer}\n"));
        let fake = Fake::new(&[]);
        let good = dir.path().join("msg-ok").display().to_string();
        let ok = command(&dir, &fake, &["check-message", &good]);
        assert_eq!(ok.0, 0);
        assert!(ok.1.ends_with("ok message\n"), "{}", ok.1);
        let path = dir.path().join("msg-bad").display().to_string();
        let bad = command(&dir, &fake, &["check-message", &path]);
        assert_eq!(bad.0, 1);
        assert!(
            bad.1.lines().any(|line| line == "FAIL message"),
            "{}",
            bad.1
        );
    }

    #[test]
    fn stage_exports_the_index_and_refuses_other_folders() {
        let dir = project();
        let fake = Fake::new(&[]);
        let good = dir.path().join("kioku-check/tree").display().to_string();
        let ok = command(&dir, &fake, &["stage", &good]);
        assert_eq!((ok.0, ok.1.as_str()), (0, ""));
        assert!(
            fake.calls()
                .iter()
                .any(|call| call.contains("checkout-index"))
        );
        let other = dir.path().join("crates").display().to_string();
        let refused = command(&dir, &fake, &["stage", &other]);
        assert_eq!(refused.0, 1);
        assert!(refused.1.starts_with("FAIL stage\n"));
        assert!(dir.path().join("crates/a/src/lib.rs").exists());
    }

    #[test]
    fn an_unreadable_message_file_fails() {
        let dir = project();
        let path = dir.path().join("absent").display().to_string();
        let (status, out, _) = command(&dir, &Fake::new(&[]), &["check-message", &path]);
        assert_eq!(status, 1);
        assert!(out.starts_with("FAIL message"));
    }

    #[test]
    fn anything_else_is_a_usage_error_with_status_2() {
        for args in [
            &[][..],
            &["nope"][..],
            &["check", "extra"][..],
            &["check-message"][..],
        ] {
            let (status, out, err) = command(&project(), &Fake::new(&[]), args);
            assert_eq!(status, 2, "{args:?}");
            assert_eq!(out, "");
            assert!(err.contains("usage"));
        }
    }

    #[test]
    fn the_root_is_found_from_a_folder_below_it() {
        let dir = project();
        dir.write("crates/a/src/deep/file.rs", "");
        let found = find_root(&dir.path().join("crates/a/src/deep"));
        assert_eq!(found.as_deref(), Some(dir.path()));
        let empty = TempDir::new();
        assert!(find_root(empty.path()).is_none_or(|found| !found.starts_with(empty.path())));
    }
}
