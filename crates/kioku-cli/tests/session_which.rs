//! Which session a command works in: `KIOKU_SESSION` wins; without it, the pointer that the hook of the start of a
//! session of Claude Code leaves for the process that runs the session; without a pointer, `CLAUDE_CODE_SESSION_ID`
//! when it has the shape of a session id. With none of them the session commands answer as they always did.

#[path = "support/compact.rs"]
mod compacts;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use compacts::{COMPACT, compact_input, hook, reply};
use harness::{Out, Sandbox, TestResult};
use sessions::{first_line, folder};
use std::path::{Path, PathBuf};
use tasks::ready;

const CLAUDE: &str = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";

fn pointers(sandbox: &Sandbox) -> PathBuf {
    folder(sandbox).join("process")
}

fn show(
    sandbox: &Sandbox,
    app: &Path,
    env: &[(&str, &str)],
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut run = sandbox.kioku(&["session", "show"]).agent("bo").dir(app);
    for (name, value) in env {
        run = run.env(name, value);
    }
    run.run()
}

fn a_dead_process() -> Result<u32, Box<dyn std::error::Error>> {
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_kioku"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let pid = child.id();
    child.wait()?;
    Ok(pid)
}

// the id of Claude Code is the session when nothing else is given; the hook of a start of any kind leaves a pointer for
// the process that launched it, which a command launched by the same process reads before that id; a pointer whose
// process is not the one alive with that number is not read, and the stale pointers go when one is written; a shell
// between the launcher and the command is skipped; KIOKU_SESSION wins over both. A system that is neither Linux nor macOS
// neither writes nor reads the pointer: there only what does not need it is looked at. The system is the one the test was
// built for, so that Linux or macOS losing its process lookup fails the test.
#[test]
fn the_session_comes_from_kioku_session_then_the_pointer_then_claude_code() -> TestResult {
    let (sandbox, app) = ready()?;
    let id = [("CLAUDE_CODE_SESSION_ID", CLAUDE)];
    let out = show(&sandbox, &app, &id)?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        first_line(&out),
        format!("session {CLAUDE} | 0 of 8 | rung none")
    );
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        let wins = show(&sandbox, &app, &[id[0], ("KIOKU_SESSION", "k-wins")])?;
        assert_eq!(first_line(&wins), "session k-wins | 0 of 8 | rung none");
        eprintln!(
            "SKIPPED the pointer of the_session_comes_from_kioku_session_then_the_pointer_then_claude_code: this system is neither Linux nor macOS"
        );
        return Ok(());
    }

    let ours = pointers(&sandbox).join(std::process::id().to_string());
    std::fs::create_dir_all(pointers(&sandbox))?;
    std::fs::write(&ours, "kioku-pointer 1\n1\nnot-this-one\n")?;
    let dead = pointers(&sandbox).join(a_dead_process()?.to_string());
    std::fs::write(&dead, "kioku-pointer 1\n1\ngone\n")?;
    let out = show(&sandbox, &app, &id)?;
    assert_eq!(
        first_line(&out),
        format!("session {CLAUDE} | 0 of 8 | rung none")
    );

    for (session, source) in [
        ("p-start", "startup"),
        ("p-clear", "clear"),
        ("p-back", "resume"),
    ] {
        let input = compact_input(&app, session, source);
        let said = hook(&sandbox, &COMPACT, Some("bo"), None, &app, input.as_bytes())?;
        assert!(reply(&said)?.is_empty(), "{said:?}");
        assert!(!dead.exists());
        let out = show(&sandbox, &app, &id)?;
        assert_eq!(out.code, 0, "{out:?}");
        assert_eq!(
            first_line(&out),
            format!("session {session} | 0 of 8 | rung none")
        );
    }
    let mut shell = if cfg!(windows) {
        let mut c = std::process::Command::new("cmd.exe");
        c.args(["/C", "kioku.exe session show"]);
        c
    } else {
        let mut c = std::process::Command::new("/bin/sh");
        c.args(["-c", "kioku session show; true"]);
        c
    };
    let through_a_shell = harness::emptied(&mut shell)
        .env(
            "PATH",
            Path::new(env!("CARGO_BIN_EXE_kioku"))
                .parent()
                .ok_or("a folder")?,
        )
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", "bo")
        .env(id[0].0, id[0].1)
        .current_dir(&app)
        .output()?;
    let said = String::from_utf8_lossy(&through_a_shell.stdout);
    assert!(
        said.starts_with("session p-back | 0 of 8 | rung none\n"),
        "{through_a_shell:?}"
    );
    let wins = show(&sandbox, &app, &[id[0], ("KIOKU_SESSION", "k-wins")])?;
    assert_eq!(first_line(&wins), "session k-wins | 0 of 8 | rung none");
    Ok(())
}

// outside Claude Code, with no session declared, the session commands answer as they always did: exit 2 and the line
// that names KIOKU_SESSION; an id of Claude Code that is not shaped like one does not count.
#[test]
fn with_no_session_declared_the_commands_answer_as_always() -> TestResult {
    let (sandbox, app) = ready()?;
    for env in [Vec::new(), vec![("CLAUDE_CODE_SESSION_ID", "not-an-id")]] {
        for words in [
            &["session", "show"][..],
            &["session", "close"],
            &["session", "agree", "k", "a text"],
        ] {
            let mut run = sandbox.kioku(words).agent("bo").dir(&app);
            for (name, value) in &env {
                run = run.env(name, value);
            }
            let out = run.run()?;
            assert_eq!(out.code, 2, "{words:?} {env:?}: {out:?}");
            assert!(out.stdout.is_empty(), "{out:?}");
            assert!(
                out.stderr.contains(
                    "KIOKU_SESSION is not set; whoever launches the program gives the session in it, and the program does not guess it"
                ),
                "{out:?}"
            );
        }
    }
    assert!(!folder(&sandbox).exists());
    Ok(())
}
