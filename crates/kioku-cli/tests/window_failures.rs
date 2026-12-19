//! A failure of the warning does not stop the session and does not talk: with no house, a folder that is not a house, a
//! broken database, an input that is broken in each way, a mark that cannot be left or a record that cannot be read, the
//! answer is an empty object. The only thing said to the person is that the warning could not be rearmed.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use std::path::Path;
use std::process::{Command, Stdio};
use window::{BATCH, COMPACT, PROMPT, Record, Res, Window, said};

fn full(win: &Window) -> Res<std::path::PathBuf> {
    win.record(&Record::default().with(&said(370_000)))
}

fn silent(out: &harness::Out) {
    assert_eq!(out.stdout, "{}\n", "{out:?}");
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
}

// with no house, with a house that does not exist, with the variable empty and with a folder that is not a house, nothing
// is said and nothing is made, also when rearming.
#[test]
fn without_a_house_nothing_is_said_and_nothing_is_made() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let outside = win.sandbox.outside();
    for moment in [PROMPT, BATCH, COMPACT] {
        let mut call = win.call(moment, &path);
        call.extra = serde_json::json!({"source": "compact", "cwd": outside.display().to_string()});
        let none = win.run_tweaked(&call, win.input(&call).to_string().as_bytes(), |r| {
            r.no_home().dir(&outside)
        })?;
        silent(&none);
        let missing = outside.join("missing");
        let gone = win.run_tweaked(&call, win.input(&call).to_string().as_bytes(), |r| {
            r.home_var(&missing.display().to_string()).dir(&outside)
        })?;
        silent(&gone);
        assert!(!missing.exists());
        let empty = win.run_tweaked(&call, win.input(&call).to_string().as_bytes(), |r| {
            r.home_var("").dir(&outside)
        })?;
        silent(&empty);
        let folder = outside.join("plain");
        std::fs::create_dir_all(&folder)?;
        let plain = win.run_tweaked(&call, win.input(&call).to_string().as_bytes(), |r| {
            r.home_var(&folder.display().to_string()).dir(&folder)
        })?;
        silent(&plain);
        assert!(!folder.join(".kioku").exists(), "{moment}");
    }
    assert!(!outside.join(".kioku").exists());
    Ok(())
}

// the warning and the rearming do not depend on the database: with it broken the owner is warned and the mark is
// taken off.
#[test]
fn a_broken_database_does_not_stop_the_warning_or_the_rearming() -> Res<()> {
    let win = Window::new()?;
    std::fs::write(
        win.sandbox.database(),
        "this is not a database, just text that is long enough",
    )?;
    let path = full(&win)?;
    let call = win.call(PROMPT, &path);
    let session = call.session.clone().ok_or("s")?;
    assert!(win.answer(&call)?.warned());
    assert!(win.mark(&session).exists());
    let mut compact = win.call(COMPACT, &path);
    compact.session = Some(session.clone());
    compact.extra = serde_json::json!({"source": "compact"});
    let out = win.run(&compact)?;
    assert!(!out.stdout.contains("rearmed"), "{out:?}");
    assert!(!win.mark(&session).exists());
    Ok(())
}

// an input that is broken in any way says nothing in each of the three moments and leaves no mark: empty, text, a list, null,
// an empty object, cut, not UTF-8, a number before it, two objects, an object with something after it.
#[test]
fn a_broken_input_says_nothing() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let call = win.call(PROMPT, &path);
    let good = win.input(&call).to_string();
    let mut cut = good.clone().into_bytes();
    cut.truncate(cut.len() - 3);
    let mut not_utf8 = vec![0xff, 0xfe];
    not_utf8.extend_from_slice(good.as_bytes());
    let broken: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("text", b"it is not json".to_vec()),
        ("null", b"null".to_vec()),
        ("empty object", b"{}".to_vec()),
        ("list", format!("[{good}]").into_bytes()),
        ("two objects", format!("{good}{{}}").into_bytes()),
        ("something after", format!("{good} x").into_bytes()),
        ("cut", cut),
        ("not utf-8", not_utf8),
        ("number before", format!("5 {good}").into_bytes()),
    ];
    for (name, bytes) in &broken {
        for moment in [PROMPT, BATCH, COMPACT] {
            let mut each = win.call(moment, &path);
            each.session = call.session.clone();
            silent(&win.run_bytes(&each, bytes)?);
            assert!(
                !win.mark(call.session.as_deref().unwrap_or("")).exists(),
                "{name} {moment}"
            );
        }
    }
    assert!(win.answer(&call)?.warned());
    Ok(())
}

// a folder of the sessions that is a file, so that the mark cannot be left, says nothing: warning without being able to
// remember would be warning in each batch.
#[test]
fn a_mark_that_cannot_be_left_is_no_warning() -> Res<()> {
    let win = Window::new()?;
    let folder = win.sandbox.house().join(".kioku").join("session");
    std::fs::write(&folder, "")?;
    let path = full(&win)?;
    assert!(!win.answer(&win.call(PROMPT, &path))?.warned());
    assert!(folder.is_file());
    Ok(())
}

// a folder in the place of the mark says that the session was warned already; rearming then fails, says so to the person
// in the message of the moment that follows a compact, in one line, and leaves what was in the place as it was.
#[test]
fn a_mark_that_cannot_be_taken_off_is_said_to_the_person() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let call = win.call(PROMPT, &path);
    let session = call.session.clone().ok_or("s")?;
    assert!(win.answer(&call)?.warned());
    let mark = win.mark(&session);
    std::fs::remove_file(&mark)?;
    std::fs::create_dir_all(mark.join("inside"))?;
    std::fs::write(mark.join("inside").join("x"), "kept")?;
    assert!(!win.answer(&call)?.warned());
    let mut compact = win.call(COMPACT, &path);
    compact.session = Some(session.clone());
    compact.extra = serde_json::json!({"source": "compact"});
    let answer = win.answer(&compact)?;
    let text = answer.message.ok_or("a message")?;
    assert!(text.starts_with("Kioku: "), "{text}");
    assert!(
        text.contains("the context warning could not be rearmed (")
            && text.contains("), so it will not warn again in this session"),
        "{text}"
    );
    assert!(text.bytes().all(|b| (0x20..=0x7e).contains(&b)), "{text}");
    assert!(
        !text.contains(&win.sandbox.house().display().to_string()),
        "{text}"
    );
    assert_eq!(
        std::fs::read_to_string(mark.join("inside").join("x"))?,
        "kept"
    );
    let mut startup = compact_with(&win, &path, &session, "startup");
    startup.extra = serde_json::json!({"source": "startup"});
    assert!(win.answer(&startup)?.message.is_none());
    Ok(())
}

fn compact_with<'a>(win: &Window, path: &Path, session: &str, source: &str) -> window::Call<'a> {
    let mut call = win.call(COMPACT, path);
    call.session = Some(session.to_owned());
    call.extra = serde_json::json!({"source": source});
    call
}

// when the answer cannot be written (the output is full) no mark is left, and the next call warns: the warning was not
// spent on an answer that nobody read.
#[test]
fn a_warning_that_cannot_be_written_leaves_no_mark() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let call = win.call(PROMPT, &path);
    let session = call.session.clone().ok_or("s")?;
    if !std::path::Path::new("/dev/full").exists() {
        eprintln!(
            "SKIPPED a_warning_that_cannot_be_written_leaves_no_mark: this system has no /dev/full"
        );
        return Ok(());
    }
    let full_output = std::fs::OpenOptions::new().write(true).open("/dev/full")?;
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_kioku"));
    harness::emptied(&mut cmd);
    let mut child = cmd
        .args(["hook", "claude-code", PROMPT])
        .env(kioku_core::platform::USER_HOME_VAR, win.sandbox.user_home())
        .env("KIOKU_HOME", win.sandbox.house())
        .env("KIOKU_AGENT", "bo")
        .env("CLAUDE_CONFIG_DIR", &win.config)
        .env("CLAUDE_PROJECT_DIR", &win.project)
        .env("KIOKU_MANAGED_SETTINGS", &win.managed)
        .current_dir(win.sandbox.house())
        .stdin(Stdio::piped())
        .stdout(full_output)
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut input) = child.stdin.take() {
        std::io::Write::write_all(&mut input, win.input(&call).to_string().as_bytes())?;
    }
    child.wait()?;
    assert!(!win.mark(&session).exists());
    assert!(win.answer(&call)?.warned());
    Ok(())
}
