//! Runs a unit test again in a child process with a clean environment, for what only a whole process can show.

use std::process::{Command, Output, Stdio};

/// The variable that tells a test that it is the child.
const CHILD_VAR: &str = "KIOKU_TEST_CHILD";

/// Whether this process is the child of `rerun`.
pub(crate) fn is_child() -> bool {
    std::env::var_os(CHILD_VAR).is_some()
}

/// Runs the unit test `name` (its whole path) in a child process that has only `env` and the mark of the child, in the
/// system temporary folder (so walking up from the working folder never lands in the developer's house), with nothing
/// on its standard input, and gives what the child said.
pub(crate) fn rerun(name: &str, env: &[(&str, &str)]) -> Output {
    let program = std::env::current_exe().expect("the test program");
    Command::new(program)
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .current_dir(std::env::temp_dir())
        .env_clear()
        .envs(env.iter().copied())
        .env(CHILD_VAR, "1")
        .stdin(Stdio::null())
        .output()
        .expect("the child runs")
}
