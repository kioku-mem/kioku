//! The trust of `kioku admin hookup` on Windows: the owner and the permissions are not checked, the program has to be
//! under `USERPROFILE` or under `ProgramFiles`, and the answer says so in a note.
#![cfg(windows)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, emptied};
use std::path::Path;
use std::process::Command;

const NOTE: &str = "note: on Windows the owner and the permissions of the program and of its folders are not checked: it is trusted because it is under the folder of the user (USERPROFILE) or under Program Files";

/// `kioku admin hookup claude-code --agent bo` run from the copy of the program at `exe`.
fn hookup(
    sandbox: &Sandbox,
    exe: &Path,
) -> Result<(i32, String, String), Box<dyn std::error::Error>> {
    let done = emptied(&mut Command::new(exe))
        .args(["admin", "hookup", "claude-code", "--agent", "bo"])
        .env("USERPROFILE", sandbox.user_home())
        .env("KIOKU_HOME", sandbox.house())
        .current_dir(sandbox.house())
        .output()?;
    Ok((
        done.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&done.stdout).into_owned(),
        String::from_utf8_lossy(&done.stderr).into_owned(),
    ))
}

// a program under the folder of the user is shown, with the note that says what was not checked; the same program
// outside it and outside Program Files is refused, and the refusal says where to put it.
#[test]
fn a_program_under_the_folder_of_the_user_is_shown_with_a_note() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let inside = sandbox.user_home().join("bin").join("kioku.exe");
    std::fs::create_dir_all(sandbox.user_home().join("bin"))?;
    std::fs::copy(env!("CARGO_BIN_EXE_kioku"), &inside)?;
    let (code, out, err) = hookup(&sandbox, &inside)?;
    assert_eq!(code, 0, "{err}");
    assert!(out.lines().any(|line| line == NOTE), "{out}");
    let outside = sandbox.outside().join("kioku.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_kioku"), &outside)?;
    let (code, out, err) = hookup(&sandbox, &outside)?;
    assert_eq!(code, 1, "{out}");
    assert!(
        err.contains(
            "is neither under the folder of the user (USERPROFILE) nor under Program Files"
        ),
        "{err}"
    );
    assert!(
        err.contains("hint: install the program under the folder of the user (USERPROFILE) or under Program Files"),
        "{err}"
    );
    Ok(())
}
