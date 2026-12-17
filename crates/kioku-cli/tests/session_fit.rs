//! A note of a session that does not fit: the refusal says how many letters the text has and the most that fit, and
//! gives the command again with the text cut at its last whole word that fits, ready to run.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use sessions::{folder, go};
use std::path::Path;
use std::process::Command;
use tasks::ready;

// the refusal names the letters and the most, and its command, run by a shell as it is printed, notes the cut text;
// a text with no space is cut at the most letters, a word that ends at the most letters stays whole, and a text with a
// line break is refused for that and gets no command.
#[test]
fn a_note_that_does_not_fit_comes_back_cut_as_a_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let words = "Check that the door of the shed closes when the wind blows from the north and that the latch does not rattle at night; it's the third time this week, and the neighbours asked twice already about it.";
    let long = format!("{words} One more sentence.");
    let letters = long.chars().count();
    let out = go(
        &sandbox,
        Some("ana"),
        Some("s1"),
        &["session", "pending", "shed", &long, "--from", "rev"],
    )?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(
        out.stderr
            .contains(&format!("({letters} letters, 200 at most)")),
        "{out:?}"
    );
    let command = out
        .all()
        .lines()
        .find_map(|line| line.trim().strip_prefix("kioku ").map(str::to_owned))
        .ok_or("no command in the refusal")?;
    assert!(command.starts_with("session pending shed '"), "{command}");
    assert!(command.ends_with(" --from rev"), "{command}");
    assert!(!folder(&sandbox).join("s1.json").exists());

    // the shell that runs it is the one of Unix
    if cfg!(unix) {
        let exe = Path::new(env!("CARGO_BIN_EXE_kioku"));
        let dir = exe.parent().ok_or("the folder of the program")?;
        let ran = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("kioku {command}"))
            .env_clear()
            .env("PATH", dir)
            .env("KIOKU_HOME", sandbox.house())
            .env("KIOKU_AGENT", "ana")
            .env("KIOKU_SESSION", "s1")
            .output()?;
        assert!(ran.status.success(), "{ran:?}");
        let shown = go(&sandbox, Some("ana"), Some("s1"), &["session", "show"])?;
        assert!(
            shown
                .stdout
                .contains(&format!("\n- shed (pending, from rev): {words}\n")),
            "{shown:?}"
        );
    }

    let solid = "x".repeat(230);
    let out = go(
        &sandbox,
        Some("ana"),
        Some("s1"),
        &["session", "agree", "solid", &solid],
    )?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(
        out.all()
            .contains(&format!("kioku session agree solid '{}'", "x".repeat(200))),
        "{out:?}"
    );

    let exact = format!("{}defg", "abc ".repeat(49));
    let out = go(
        &sandbox,
        Some("ana"),
        Some("s1"),
        &["session", "agree", "exact", &format!("{exact} tail")],
    )?;
    assert!(
        out.all()
            .contains(&format!("kioku session agree exact '{exact}'\n")),
        "{out:?}"
    );
    let broken = format!("{}\n{}", "y".repeat(150), "z".repeat(100));
    let out = go(
        &sandbox,
        Some("ana"),
        Some("s1"),
        &["session", "agree", "broken", &broken],
    )?;
    assert!(
        out.stderr.contains("one line") && !out.all().contains("kioku session agree"),
        "{out:?}"
    );
    Ok(())
}
