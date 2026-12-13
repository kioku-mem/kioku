//! The warning of a full window is given once for each session, by the moment of the person or the one after a batch of
//! tools, and a compact rearms it: the mark that remembers it, where it lives and with what permissions, whose session
//! it is, the subagent that does not spend it, eight calls at once, and what the warning leaves written.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use window::{BATCH, COMPACT, PROMPT, Record, Res, Window, said};

/// Used tokens that reach ninety percent of the threshold of 400000.
const WARNS: u64 = 360_000;

fn full(win: &Window) -> Res<std::path::PathBuf> {
    win.record(&Record::default().with(&said(370_000)))
}

fn marks(win: &Window) -> Res<usize> {
    let folder = win.sandbox.house().join(".kioku").join("session");
    if !folder.is_dir() {
        return Ok(0);
    }
    let mut count = 0_usize;
    for entry in std::fs::read_dir(folder)? {
        count = count.saturating_add(usize::from(
            entry?.file_name().to_string_lossy().ends_with(".warned"),
        ));
    }
    Ok(count)
}

// below ninety percent the warning writes nothing (the folder of the sessions holds at most the mark of the watch); at
// ninety percent the warning is given and remembered in an empty file of 600 in a folder of 700, next to the notes of the
// session.
#[test]
fn the_warning_leaves_an_empty_private_mark() -> Res<()> {
    let win = Window::new()?;
    let below = win.record(&Record::default().with(&said(WARNS - 1)))?;
    let call = win.call(PROMPT, &below);
    assert!(!win.answer(&call)?.warned());
    assert_eq!(marks(&win)?, 0);
    let on = win.record(&Record::default().with(&said(WARNS)))?;
    let call = win.call(PROMPT, &on);
    let session = call.session.clone().ok_or("session")?;
    assert!(win.answer(&call)?.warned());
    let mark = win.mark(&session);
    assert!(mark.is_file());
    assert_eq!(std::fs::metadata(&mark)?.len(), 0);
    assert_eq!(
        std::fs::metadata(&mark)?.permissions().mode() & 0o777,
        0o600
    );
    let folder = win.sandbox.house().join(".kioku").join("session");
    assert_eq!(
        std::fs::metadata(folder)?.permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(marks(&win)?, 1);
    Ok(())
}

// once for each session, whichever moment looks, and however full the context gets; another session warns on its own.
#[test]
fn the_warning_is_given_once_for_each_session() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let mut call = win.call(PROMPT, &path);
    assert!(win.answer(&call)?.warned());
    assert!(!win.answer(&call)?.warned());
    call.moment = BATCH;
    assert!(!win.answer(&call)?.warned());
    let huge = win.record(&Record::default().with(&said(5_000_000)))?;
    let mut again = win.call(PROMPT, &huge);
    again.session = call.session.clone();
    assert!(!win.answer(&again)?.warned());
    let other = win.call(BATCH, &path);
    assert!(win.answer(&other)?.warned());
    assert!(!win.answer(&other)?.warned());
    assert_eq!(marks(&win)?, 2);
    Ok(())
}

fn compact_call(
    win: &Window,
    session: Option<&str>,
    source: serde_json::Value,
) -> window::Call<'static> {
    let mut call = win.call(COMPACT, std::path::Path::new("/nonexistent"));
    call.record = None;
    call.session = session.map(str::to_owned);
    let mut extra = serde_json::Map::new();
    extra.insert("source".to_owned(), source);
    call.extra = serde_json::Value::Object(extra);
    call
}

fn compact(win: &Window, session: Option<&str>, source: serde_json::Value) -> Res<window::Answer> {
    win.answer(&compact_call(win, session, source))
}

// a compact rearms the warning of its own session and of no other; with any other source, or none, the mark stays; a
// session that never warned, or no session, is not a failure; after the rearming the session warns again, once.
#[test]
fn a_compact_rearms_its_own_session_and_no_other() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let first = win.call(PROMPT, &path);
    let second = win.call(PROMPT, &path);
    let (one, two) = (
        first.session.clone().ok_or("s")?,
        second.session.clone().ok_or("s")?,
    );
    assert!(win.answer(&first)?.warned() && win.answer(&second)?.warned());
    let said_nothing = |answer: &window::Answer| {
        !answer
            .message
            .as_deref()
            .unwrap_or("")
            .contains("context warning")
    };
    assert!(said_nothing(&compact(&win, Some(&one), json!("compact"))?));
    assert!(!win.mark(&one).exists());
    assert!(win.mark(&two).exists());
    assert!(win.answer(&first)?.warned());
    assert!(!win.answer(&first)?.warned());
    for source in [
        json!("startup"),
        json!("resume"),
        json!("clear"),
        json!("fork"),
        json!(""),
        json!("Compact"),
        json!("COMPACT"),
        json!(" compact"),
        json!("compact "),
        json!(5),
        json!(null),
    ] {
        assert!(
            said_nothing(&compact(&win, Some(&one), source.clone())?),
            "{source}"
        );
        assert!(win.mark(&one).exists(), "{source}");
    }
    let mut none = compact_call(&win, Some(&one), json!(null));
    none.extra = json!({});
    assert!(said_nothing(&win.answer(&none)?));
    assert!(win.mark(&one).exists());
    assert!(said_nothing(&compact(
        &win,
        Some("never-warned"),
        json!("compact")
    )?));
    assert!(said_nothing(&compact(&win, None, json!("compact"))?));
    assert!(win.mark(&two).exists());
    Ok(())
}

// a compact without a session id rearms the session of the environment.
#[test]
fn a_compact_without_a_session_id_uses_the_one_of_the_environment() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let mut call = win.call(PROMPT, &path);
    call.session = None;
    call.env = vec![("KIOKU_SESSION".to_owned(), "from-env".to_owned())];
    assert!(win.answer(&call)?.warned());
    assert!(win.mark("from-env").exists());
    let mut compacted = compact_call(&win, None, json!("compact"));
    compacted.env = call.env.clone();
    win.answer(&compacted)?;
    assert!(!win.mark("from-env").exists());
    assert!(win.answer(&call)?.warned());
    Ok(())
}

// the session is the one of the input and, without it, the one of the environment; a name that is not good is as if it
// were not given; 128 letters are good and 129 are not; a field of the input does not change the house.
#[test]
fn the_session_comes_from_the_input_and_then_the_environment() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let mut call = win.call(PROMPT, &path);
    call.session = Some("from-input".to_owned());
    call.env = vec![("KIOKU_SESSION".to_owned(), "from-env".to_owned())];
    assert!(win.answer(&call)?.warned());
    assert!(win.mark("from-input").exists() && !win.mark("from-env").exists());
    let before = marks(&win)?;
    for bad in [
        json!("a b"),
        json!("../x"),
        json!("x/y"),
        json!(""),
        json!(5),
        json!(null),
        json!(["x"]),
        json!("a".repeat(129)),
    ] {
        let mut call = win.call(PROMPT, &path);
        call.session = None;
        call.extra = json!({"session_id": bad});
        assert!(!win.answer(&call)?.warned(), "{bad}");
        call.env = vec![("KIOKU_SESSION".to_owned(), "a b".to_owned())];
        assert!(!win.answer(&call)?.warned(), "{bad}");
    }
    assert_eq!(marks(&win)?, before);
    let mut bad_then_env = win.call(PROMPT, &path);
    bad_then_env.session = None;
    bad_then_env.extra = json!({"session_id": "a b"});
    bad_then_env.env = vec![("KIOKU_SESSION".to_owned(), "after-bad".to_owned())];
    assert!(win.answer(&bad_then_env)?.warned());
    assert!(win.mark("after-bad").exists());
    let mut long = win.call(PROMPT, &path);
    long.session = Some("a".repeat(128));
    assert!(win.answer(&long)?.warned());
    assert!(win.mark(&"a".repeat(128)).exists());
    let mut over = win.call(PROMPT, &path);
    over.session = Some("a".repeat(129));
    assert!(!win.answer(&over)?.warned());
    assert!(!win.mark(&"a".repeat(129)).exists());
    let other = win.sandbox.outside().join("other");
    std::fs::create_dir_all(other.join(".kioku"))?;
    let mut field = win.call(PROMPT, &path);
    field.extra =
        json!({"KIOKU_HOME": other.display().to_string(), "home": other.display().to_string()});
    assert!(win.answer(&field)?.warned());
    assert!(!other.join(".kioku").join("session").exists());
    Ok(())
}

// a subagent neither warns nor spends the warning of the session; an `agent_id` that is empty is the main session.
#[test]
fn a_subagent_does_not_spend_the_warning() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let mut call = win.call(PROMPT, &path);
    call.extra = json!({"agent_id": "agent-7", "agent_type": "Explore"});
    let session = call.session.clone().ok_or("s")?;
    assert!(!win.answer(&call)?.warned());
    call.moment = BATCH;
    assert!(!win.answer(&call)?.warned());
    assert!(!win.mark(&session).exists());
    call.moment = PROMPT;
    call.extra = json!({"agent_id": "", "agent_type": "Explore"});
    assert!(win.answer(&call)?.warned());
    Ok(())
}

// eight calls at once in one session give one warning: the mark is made in one atomic step.
#[test]
fn eight_calls_at_once_warn_once() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let call = win.call(PROMPT, &path);
    let bytes = win.input(&call).to_string().into_bytes();
    let answers: Vec<bool> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| win.run_bytes(&call, &bytes).map_err(|e| e.to_string())))
            .collect();
        runs.into_iter()
            .map(|run| {
                let out = run.join().map_err(|_| "joined".to_owned())??;
                window::parse(&out, "UserPromptSubmit")
                    .map(|a| a.warned())
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<_, String>>()
    })?;
    assert_eq!(answers.iter().filter(|warned| **warned).count(), 1);
    Ok(())
}

// the warning writes its mark and nothing else: the notes of the session are the ones it
// had, and the only other file is the mark of the watch; closing the session leaves the mark, so that a resumed session does not warn again until a compact.
#[test]
fn the_warning_writes_nothing_but_its_mark() -> Res<()> {
    let win = Window::new()?;
    let path = full(&win)?;
    let call = win.call(PROMPT, &path);
    let session = call.session.clone().ok_or("s")?;
    let agree = |text: &str| -> Res<harness::Out> {
        win.sandbox
            .kioku(&["session", "agree", "style", text])
            .agent("bo")
            .session(&session)
            .run()
    };
    assert_eq!(agree("short answers")?.code, 0);
    let shown = |win: &Window| -> Res<String> {
        Ok(win
            .sandbox
            .kioku(&["session", "show"])
            .agent("bo")
            .session(&session)
            .run()?
            .stdout)
    };
    let notes = shown(&win)?;
    assert!(win.answer(&call)?.warned());
    assert_eq!(shown(&win)?, notes);
    let others: Vec<String> =
        std::fs::read_dir(win.sandbox.house().join(".kioku").join("session"))?
            .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_, _>>()?;
    for name in &others {
        assert!(
            name.ends_with(".warned")
                || std::path::Path::new(name)
                    .extension()
                    .is_some_and(|extension| extension == "watch")
                || std::path::Path::new(name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
                || name == ".lock",
            "{name}"
        );
    }
    let closed = win
        .sandbox
        .kioku(&["session", "close"])
        .agent("bo")
        .session(&session)
        .run()?;
    assert_eq!(closed.code, 0, "{closed:?}");
    assert!(win.mark(&session).exists());
    assert!(!win.answer(&call)?.warned());
    Ok(())
}
