//! Checks that run outside programs: the formatter, clippy, the tests and the dependency reviewers.

use crate::report::Outcome;
use crate::runner::{Ran, Runner};
use std::path::Path;

/// Lines of program output kept when a tool fails.
const TAIL: usize = 40;

pub(crate) fn gate(
    id: &'static str,
    runner: &dyn Runner,
    root: &Path,
    program: &str,
    args: &[&str],
) -> Outcome {
    gate_with(id, runner, root, program, args, |ran| ran.tail(TAIL))
}

/// Like `gate`, with `pick` choosing the lines of output shown when the program fails.
fn gate_with(
    id: &'static str,
    runner: &dyn Runner,
    root: &Path,
    program: &str,
    args: &[&str],
    pick: fn(&Ran) -> Vec<String>,
) -> Outcome {
    match runner.run(program, args, root) {
        Ok(ran) if ran.success() => Outcome::ok(id),
        Ok(ran) => {
            let mut details = pick(&ran);
            if details.is_empty() {
                details.push(format!(
                    "{program} ended with status {:?} and no output",
                    ran.code
                ));
            }
            Outcome::fail(id, details)
        }
        Err(error) => Outcome::fail(id, vec![format!("could not start {program}: {error}")]),
    }
}

/// The formatter would leave the code as it is.
#[must_use]
pub fn format(runner: &dyn Runner, root: &Path) -> Outcome {
    gate(
        "format",
        runner,
        root,
        "cargo",
        &["fmt", "--all", "--", "--check"],
    )
}

/// Clippy and the compiler give no warning anywhere in the workspace.
#[must_use]
pub fn lint(runner: &dyn Runner, root: &Path) -> Outcome {
    let args = [
        "clippy",
        "--workspace",
        "--all-targets",
        "--all-features",
        "--locked",
        "--",
        "-D",
        "warnings",
    ];
    gate("lint", runner, root, "cargo", &args)
}

/// Every test passes.
#[must_use]
pub fn tests(runner: &dyn Runner, root: &Path) -> Outcome {
    gate_with(
        "tests",
        runner,
        root,
        "cargo",
        &["test", "--workspace", "--locked"],
        failed_tests,
    )
}

/// The report of the tests that failed, from the first `failures:` line to the last `test result: FAILED`
/// line, and the line of cargo that names the target to run again. The panic of a test is written to the
/// standard output, before every line of cargo, so the end of the output would not show it. Without such a
/// report, as when the code does not build, the end of the output.
fn failed_tests(ran: &Ran) -> Vec<String> {
    let lines: Vec<&str> = ran.output.lines().collect();
    let start = lines.iter().position(|line| *line == "failures:");
    let end = lines
        .iter()
        .rposition(|line| line.starts_with("test result: FAILED"));
    match (start, end) {
        (Some(start), Some(end)) if start <= end => lines
            .iter()
            .enumerate()
            .filter(|(n, line)| {
                (start..=end).contains(n) || (*n > end && line.starts_with("error: test failed"))
            })
            .map(|(_, line)| (*line).to_owned())
            .collect(),
        _ => ran.tail(TAIL),
    }
}

fn with_local_copy_note(outcome: Outcome, refreshed: bool, what: &str) -> Outcome {
    if refreshed {
        return outcome;
    }
    outcome.with_detail(&format!(
        "note: the {what} could not be refreshed; the local copy was used"
    ))
}

/// No dependency has a known security flaw.
///
/// The list of flaws is refreshed first; when that fails, the copy already on disk is used and the output says so.
#[must_use]
pub fn advisories(runner: &dyn Runner, root: &Path) -> Outcome {
    let refreshed = runner
        .run("cargo", &["audit", "update-db"], root)
        .is_ok_and(|ran| ran.success());
    let mut args = vec!["audit", "--no-fetch", "--file", "Cargo.lock"];
    if !refreshed {
        args.push("--stale");
    }
    with_local_copy_note(
        gate("advisories", runner, root, "cargo", &args),
        refreshed,
        "advisory database",
    )
}

/// Sources, bans, licenses and advisories are in order.
///
/// The databases are fetched first; when that fails, the copy already on disk is used and the output says so.
#[must_use]
pub fn deny(runner: &dyn Runner, root: &Path) -> Outcome {
    let fetched = runner
        .run("cargo", &["deny", "--locked", "fetch", "all"], root)
        .is_ok_and(|ran| ran.success());
    let args = ["deny", "--locked", "--offline", "check"];
    with_local_copy_note(
        gate("deny", runner, root, "cargo", &args),
        fetched,
        "dependency databases",
    )
}

/// Reports dependencies that have newer versions. Never fails.
#[must_use]
pub fn outdated(runner: &dyn Runner, root: &Path, has_dependencies: bool) -> Outcome {
    if !has_dependencies {
        return Outcome::skip("outdated", "no direct dependencies from outside");
    }
    let args = [
        "outdated",
        "--workspace",
        "--root-deps-only",
        "--exit-code",
        "1",
    ];
    match runner.run("cargo", &args, root) {
        Ok(ran) if ran.success() => Outcome::ok("outdated"),
        Ok(ran) => Outcome::warn("outdated", ran.tail(TAIL)),
        Err(error) => Outcome::warn(
            "outdated",
            vec![format!("could not start cargo outdated: {error}")],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::runner::fake::Fake;

    const HERE: &str = ".";

    fn root() -> &'static Path {
        Path::new(HERE)
    }

    #[test]
    fn format_fails_when_the_formatter_would_change_something() {
        let fake = Fake::new(&[("fmt", Some((1, "Diff in src/a.rs:1")))]);
        let out = format(&fake, root());
        assert_eq!((out.id, out.status), ("format", Status::Fail));
        assert!(out.details.iter().any(|d| d.contains("Diff in src/a.rs")));
        assert_eq!(format(&Fake::new(&[]), root()).status, Status::Ok);
    }

    #[test]
    fn format_asks_for_the_default_style_over_the_whole_workspace() {
        let fake = Fake::new(&[]);
        assert_eq!(format(&fake, root()).status, Status::Ok);
        assert_eq!(fake.calls(), vec!["cargo fmt --all -- --check"]);
    }

    #[test]
    fn lint_turns_every_warning_into_a_failure() {
        let fake = Fake::new(&[("clippy", Some((101, "error: needless return")))]);
        let out = lint(&fake, root());
        assert_eq!((out.id, out.status), ("lint", Status::Fail));
        assert!(out.details.iter().any(|d| d.contains("needless return")));
        let calls = Fake::new(&[]);
        assert_eq!(lint(&calls, root()).status, Status::Ok);
        assert_eq!(
            calls.calls(),
            vec!["cargo clippy --workspace --all-targets --all-features --locked -- -D warnings"]
        );
    }

    #[test]
    fn tests_fail_when_a_test_fails() {
        let fake = Fake::new(&[("test", Some((101, "test result: FAILED")))]);
        let out = tests(&fake, root());
        assert_eq!((out.id, out.status), ("tests", Status::Fail));
        let calls = Fake::new(&[]);
        assert_eq!(tests(&calls, root()).status, Status::Ok);
        assert_eq!(calls.calls(), vec!["cargo test --workspace --locked"]);
    }

    /// What `cargo test` leaves when one test fails: its standard output first, then the
    /// standard error, where the lines of cargo come after the report of the failure.
    const ONE_FAILED: &str = "\
running 2 tests
test sync::a_copy_goes_through ... FAILED
test sync::a_copy_is_kept ... ok

failures:

---- sync::a_copy_goes_through stdout ----

thread 'sync::a_copy_goes_through' panicked at crates/kioku-cli/tests/sync.rs:41:5:
assertion `left == right` failed
  left: 2
 right: 3


failures:
    sync::a_copy_goes_through

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
   Compiling kioku-core v0.1.0
   Running 01 Running 02 Running 03 Running 04 Running 05 Running 06 Running 07 Running 08
   Running 09
   Running 10
   Running 11
   Running 12
   Running 13
   Running 14
   Running 15
   Running 16
   Running 17
   Running 18
   Running 19
   Running 20
   Running 21
   Running 22
   Running 23
   Running 24
   Running 25
   Running 26
   Running 27
   Running 28
   Running 29
   Running 30
   Running 31
   Running 32
   Running 33
   Running 34
   Running 35
   Running 36
   Running 37
   Running 38
   Running 39
   Running 40
   Running 41
   Running 42
error: test failed, to rerun pass `-p kioku-cli --test sync`
";

    #[test]
    fn a_failed_test_shows_its_assertion_not_the_lines_of_cargo() {
        let fake = Fake::new(&[("test", Some((101, ONE_FAILED)))]);
        let out = tests(&fake, root());
        assert_eq!(out.status, Status::Fail);
        let text = out.details.join("\n");
        for wanted in [
            "---- sync::a_copy_goes_through stdout ----",
            "assertion `left == right` failed",
            " right: 3",
            "    sync::a_copy_goes_through",
            "test result: FAILED. 1 passed; 1 failed",
            "error: test failed, to rerun pass `-p kioku-cli --test sync`",
        ] {
            assert!(text.contains(wanted), "missing {wanted:?} in:\n{text}");
        }
        assert_eq!(out.details.first().map(String::as_str), Some("failures:"));
        assert!(!text.contains("Running"), "{text}");
        assert!(!text.contains("a_copy_is_kept"), "{text}");
    }

    #[test]
    fn a_failure_without_a_report_of_tests_shows_the_end_of_the_output() {
        let fake = Fake::new(&[(
            "test",
            Some((
                101,
                "   Compiling a v0.1.0\nerror[E0425]: cannot find value `x`",
            )),
        )]);
        let out = tests(&fake, root());
        assert_eq!(out.status, Status::Fail);
        assert_eq!(
            out.details,
            vec![
                "   Compiling a v0.1.0",
                "error[E0425]: cannot find value `x`"
            ]
        );
    }

    #[test]
    fn a_tool_that_cannot_start_is_a_failure_not_a_pass() {
        let checks: [fn(&dyn Runner, &Path) -> Outcome; 5] =
            [format, lint, tests, advisories, deny];
        for check in checks {
            let fake = Fake::new(&[("cargo", None)]);
            let out = check(&fake, root());
            assert_eq!(out.status, Status::Fail, "{}", out.id);
            assert!(
                out.details.iter().any(|d| d.contains("could not start")),
                "{}",
                out.id
            );
        }
    }

    #[test]
    fn advisories_pass_when_the_database_is_fresh_and_clean() {
        let fake = Fake::new(&[]);
        let out = advisories(&fake, root());
        assert_eq!((out.status, out.details.len()), (Status::Ok, 0));
    }

    #[test]
    fn advisories_fail_on_a_known_flaw_even_with_a_fresh_database() {
        let fake = Fake::new(&[(
            "--file Cargo.lock",
            Some((1, "Crate: time\nID: RUSTSEC-2020-0071")),
        )]);
        let out = advisories(&fake, root());
        assert_eq!(out.status, Status::Fail);
        assert!(out.details.iter().any(|d| d.contains("RUSTSEC-2020-0071")));
        assert!(!fake.calls().iter().any(|c| c.contains("--stale")));
    }

    #[test]
    fn advisories_use_the_local_copy_and_say_so_when_the_update_fails() {
        let fake = Fake::new(&[("update-db", Some((1, "network down")))]);
        let out = advisories(&fake, root());
        assert_eq!(out.status, Status::Ok);
        assert!(out.details.iter().any(|d| d.contains("local copy")));
        assert!(
            fake.calls()
                .iter()
                .any(|c| c.contains("--no-fetch") && c.contains("--stale"))
        );
    }

    #[test]
    fn advisories_fail_when_there_is_no_copy_to_fall_back_on() {
        let fake = Fake::new(&[
            ("update-db", Some((1, "network down"))),
            ("--file", Some((1, "error: no advisory database"))),
        ]);
        let out = advisories(&fake, root());
        assert_eq!(out.status, Status::Fail);
        assert!(
            out.details
                .iter()
                .any(|d| d.contains("no advisory database"))
        );
    }

    #[test]
    fn deny_fails_when_cargo_deny_complains_and_works_offline_after_a_fetch() {
        let fake = Fake::new(&[("check", Some((1, "error[banned]: crate is banned")))]);
        let out = deny(&fake, root());
        assert_eq!((out.id, out.status), ("deny", Status::Fail));
        assert!(out.details.iter().any(|d| d.contains("banned")));
        assert_eq!(
            fake.calls(),
            vec![
                "cargo deny --locked fetch all",
                "cargo deny --locked --offline check"
            ]
        );
    }

    #[test]
    fn deny_passes_and_mentions_a_failed_fetch() {
        let fake = Fake::new(&[("fetch", Some((1, "network down")))]);
        let out = deny(&fake, root());
        assert_eq!(out.status, Status::Ok);
        assert!(out.details.iter().any(|d| d.contains("local copy")));
        assert_eq!(deny(&Fake::new(&[]), root()).details.len(), 0);
    }

    #[test]
    fn outdated_only_warns_and_only_when_there_are_dependencies() {
        let fake = Fake::new(&[("outdated", Some((1, "time 0.1 -> 0.3")))]);
        assert_eq!(outdated(&fake, root(), false).status, Status::Skip);
        assert_eq!(fake.calls(), Vec::<String>::new());
        let out = outdated(&fake, root(), true);
        assert_eq!((out.id, out.status), ("outdated", Status::Warn));
        assert!(out.details.iter().any(|d| d.contains("0.3")));
        assert_eq!(outdated(&Fake::new(&[]), root(), true).status, Status::Ok);
        assert_eq!(
            outdated(&Fake::new(&[("outdated", None)]), root(), true).status,
            Status::Warn
        );
    }
}
