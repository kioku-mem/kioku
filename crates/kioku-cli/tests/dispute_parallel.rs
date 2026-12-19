//! Two disputes of the same pair at the same time open one question: the second waits for the first and is told that the
//! owner already has it, and neither fails.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use std::process::{Command, Stdio};

const ROUNDS: usize = 5;

fn dispute(
    sandbox: &Sandbox,
    agent: &'static str,
    first: String,
    second: String,
) -> std::thread::JoinHandle<(bool, String)> {
    let (house, user) = (sandbox.house(), sandbox.user_home());
    std::thread::spawn(move || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kioku"));
        let done = harness::emptied(&mut command)
            .args(["dispute", &first, "--against", &second])
            .env(kioku_core::platform::USER_HOME_VAR, &user)
            .env("KIOKU_HOME", &house)
            .env("KIOKU_AGENT", agent)
            .current_dir(&house)
            .stdin(Stdio::null())
            .output();
        match done {
            Ok(output) => (
                output.status.success(),
                String::from_utf8_lossy(&output.stdout).into_owned(),
            ),
            Err(error) => (false, error.to_string()),
        }
    })
}

#[test]
fn two_disputes_of_the_same_pair_open_one_task() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    for round in 0..ROUNDS {
        sandbox.save(
            "ana",
            "knowledge",
            &format!("Left claim {round}"),
            &format!("The left side is red {round}"),
        )?;
        sandbox.save(
            "bo",
            "knowledge",
            &format!("Right claim {round}"),
            &format!("The right side is blue {round}"),
        )?;
        let raw = sandbox.raw()?;
        let newest: i64 = raw.query_row("SELECT max(id) FROM memory", [], |row| row.get(0))?;
        let (left, right) = (newest - 1, newest);
        let first = dispute(&sandbox, "ana", left.to_string(), right.to_string());
        let second = dispute(&sandbox, "bo", right.to_string(), left.to_string());
        let (first_ok, first_said) = first.join().map_err(|_| "a dispute panicked")?;
        let (second_ok, second_said) = second.join().map_err(|_| "a dispute panicked")?;
        assert!(first_ok && second_ok, "{first_said:?} {second_said:?}");
        let said = format!("{first_said}{second_said}");
        let opened = said
            .lines()
            .filter(|line| line.starts_with("disputed #"))
            .count();
        let already = said
            .lines()
            .filter(|line| line.starts_with("already with the owner: "))
            .count();
        assert_eq!((opened, already), (1, 1), "{said}");
        let tasks: i64 = raw.query_row(
            "SELECT count(*) FROM task WHERE title IN (?1, ?2)",
            (
                format!("resolve #{left} against #{right}"),
                format!("resolve #{right} against #{left}"),
            ),
            |row| row.get(0),
        )?;
        assert_eq!(tasks, 1);
    }
    Ok(())
}
