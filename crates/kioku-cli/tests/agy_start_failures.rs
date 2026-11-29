//! What `kioku hook antigravity session-start` says when the start does not come whole: a house that does not answer, any
//! other failure, a command that does not arrive in time while the others do, and an input that never ends. The model
//! reads facts and never the cause; the person reads the cause; the status is always 0 and the errors stay empty.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{
    CHAT, NO_ANSWER, NO_OPENING, chat_input, expected_start, hook_with_open_input, injected,
};
use harness::{Out, Sandbox, TestResult};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::Path;
use tasks::{open, ready};

/// What the model reads when the start failed with the words `how`.
fn failed_text(how: &str) -> String {
    format!(
        "Kioku could not prepare the opening ({how}): this session runs without the opening of the memory, and the owner of the house does not know yet. Kioku may still answer: `kioku search <words>` and `kioku list` work even when the opening failed."
    )
}

/// Runs a command of Kioku as `agent` with `home` as the house (none: not set), in `dir`.
fn command(
    sandbox: &Sandbox,
    home: Option<&str>,
    agent: Option<OsString>,
    dir: &Path,
    args: &[&str],
    input: &[u8],
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut run = sandbox.kioku(args).dir(dir).stdin(input);
    run = match home {
        None => run.no_home(),
        Some(value) => run.home_var(value),
    };
    match agent {
        Some(name) => run.agent_os(name).run(),
        None => run.run(),
    }
}

fn start_in(
    sandbox: &Sandbox,
    home: Option<&str>,
    agent: Option<OsString>,
    dir: &Path,
) -> Result<Out, Box<dyn std::error::Error>> {
    let input = chat_input("SessionStart", dir, CHAT, "");
    command(
        sandbox,
        home,
        agent,
        dir,
        &["hook", "antigravity", "session-start"],
        input.as_bytes(),
    )
}

// a house that does not answer: the model always reads the same fixed text, that of Claude Code, and the person reads the
// line of the brief; the same for a house that is not there, one without a base, a broken one and a foreign one.
#[test]
fn a_house_that_does_not_answer_is_said_with_one_fixed_text() -> TestResult {
    let (sandbox, _) = ready()?;
    let root = sandbox.root().to_path_buf();
    let (bare, broken, empty, foreign) = (
        root.join("bare"),
        root.join("broken"),
        root.join("empty"),
        root.join("foreign"),
    );
    std::fs::create_dir_all(&bare)?;
    for dir in [&broken, &empty, &foreign] {
        std::fs::create_dir_all(dir.join(".kioku"))?;
    }
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database, only text long enough to look like a file",
    )?;
    std::fs::write(empty.join(".kioku").join("kioku.db"), "")?;
    rusqlite::Connection::open(foreign.join(".kioku").join("kioku.db"))?
        .execute_batch("CREATE TABLE x(a)")?;
    let outside = sandbox.outside();
    let hostile = format!("{}/ho\nstil\u{1b}[31mx", root.display());
    let cases: Vec<(Option<String>, &Path)> = vec![
        (None, &outside),
        (Some(root.join("not-there").display().to_string()), &outside),
        (Some(bare.display().to_string()), &bare),
        (Some(broken.display().to_string()), &broken),
        (Some(empty.display().to_string()), &empty),
        (Some(foreign.display().to_string()), &foreign),
        (Some(String::new()), &outside),
        (Some(hostile), &outside),
    ];
    for (home, dir) in &cases {
        let brief = command(
            &sandbox,
            home.as_deref(),
            Some("bo".into()),
            dir,
            &["brief"],
            b"",
        )?;
        assert_eq!(brief.code, 3, "{home:?}: {brief:?}");
        let line = brief.stdout.trim_end_matches('\n');
        let out = start_in(&sandbox, home.as_deref(), Some("bo".into()), dir)?;
        let (text, notice) = injected(&out)?;
        assert_eq!(text, NO_ANSWER, "{home:?}");
        assert_eq!(
            notice.as_deref(),
            Some(
                format!("Kioku does not answer, so this session goes without memory: {line}")
                    .as_str()
            ),
            "{home:?}"
        );
        for bad in ["KIOKU_HOME", "|", "/"] {
            assert!(!text.contains(bad), "{bad}: {text}");
        }
        assert!(text.is_ascii(), "{text}");
    }
    Ok(())
}

// any other failure of the start: the model reads that the session goes without it, with the code; only the person reads
// the cause, which is not memory and is not given to the model.
#[test]
fn any_other_failure_gives_the_code_to_the_model_and_the_cause_to_the_person() -> TestResult {
    let (sandbox, app) = ready()?;
    let house = sandbox.house();
    let home = house.to_str().ok_or("path")?;
    let cases: Vec<(Option<OsString>, &str)> = vec![
        (None, "KIOKU_AGENT"),
        (Some("zq9".into()), "zq9"),
        (Some(OsString::from_vec(vec![0xff])), "UTF-8"),
        (Some(OsString::new()), "empty"),
    ];
    for (agent, cause) in cases {
        let first = command(
            &sandbox,
            Some(home),
            agent.clone(),
            &app,
            &["list", "--drawers"],
            b"",
        )?;
        assert!(![0, 3].contains(&first.code), "{first:?}");
        let line = first.stderr.lines().next().ok_or("a line")?;
        let out = start_in(&sandbox, Some(home), agent, &app)?;
        let (text, notice) = injected(&out)?;
        assert_eq!(
            text,
            failed_text(&format!("it failed with code {}", first.code))
        );
        assert_eq!(
            notice,
            Some(format!(
                "Kioku could not prepare the opening (code {}): {line}",
                first.code
            ))
        );
        assert!(
            notice.as_deref().is_some_and(|n| n.contains(cause)),
            "{cause}"
        );
        assert!(!text.contains(cause), "{cause}: {text}");
        assert!(text.is_ascii(), "{text}");
    }
    Ok(())
}

// another writer holds the base: the opening waits for its turn and does not arrive in time, and what did arrive is given
// whole with the line that says what did not; the person reads which command was missing. The answer comes before the
// deadline of the hook, not at it, and nothing is written.
#[test]
fn what_arrives_is_given_though_another_command_does_not() -> TestResult {
    let (sandbox, app) = ready()?;
    open(&sandbox, "bo", "Keep this one")?;
    let whole = expected_start(&sandbox, "bo", &app)?;
    let (before_opening, _) = whole
        .split_once("\n\nThe opening of the drawer of this folder:\n")
        .ok_or("the opening is in the text")?;
    let expected = format!("{before_opening}\n\n{NO_OPENING}");
    let database = std::fs::read(sandbox.database())?;
    let writer = sandbox.raw()?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    let input = chat_input("SessionStart", &app, CHAT, "");
    let began = std::time::Instant::now();
    let out = sandbox
        .kioku(&["hook", "antigravity", "session-start"])
        .agent("bo")
        .dir(&app)
        .env("KIOKU_HOOK_DEADLINE", "4")
        .stdin(input.as_bytes())
        .run()?;
    let took = began.elapsed();
    writer.execute_batch("ROLLBACK")?;
    let (text, notice) = injected(&out)?;
    assert_eq!(text, expected);
    assert_eq!(
        notice.as_deref(),
        Some("Kioku did not deliver all of the start of this chat: kioku brief")
    );
    assert!(took >= std::time::Duration::from_millis(2_000), "{took:?}");
    assert!(took <= std::time::Duration::from_millis(3_500), "{took:?}");
    assert_eq!(std::fs::read(sandbox.database())?, database);
    Ok(())
}

// an input that does not finish arriving spends the deadline, and the start is said as "does not answer", with the seconds.
#[test]
fn an_input_that_never_ends_spends_the_deadline_of_the_start() -> TestResult {
    let (sandbox, app) = ready()?;
    let (out, took) = hook_with_open_input(&sandbox, "session-start", "bo", &app, Some("2"))?;
    let (text, notice) = injected(&out)?;
    assert_eq!(text, NO_ANSWER);
    assert_eq!(
        notice.as_deref(),
        Some(
            "Kioku does not answer: the opening did not arrive in 2 s, so this session goes without memory"
        )
    );
    assert!((1_500..7_000).contains(&took), "{took}");
    Ok(())
}

// the other two moments under the same input: the command goes through and a call to the model is left alone.
#[test]
fn an_input_that_never_ends_lets_the_other_moments_go() -> TestResult {
    let (sandbox, app) = ready()?;
    let (out, took) = hook_with_open_input(&sandbox, "pre-tool-use", "bo", &app, Some("2"))?;
    assert!(agy::is_allow(&out)?, "{out:?}");
    assert!((1_500..7_000).contains(&took), "{took}");
    let (out, took) = hook_with_open_input(&sandbox, "pre-invocation", "bo", &app, Some("2"))?;
    assert!(agy::is_empty(&out)?, "{out:?}");
    assert!((1_500..7_000).contains(&took), "{took}");
    Ok(())
}

// with no `KIOKU_HOOK_DEADLINE` each moment uses its own: five seconds in `pre-tool-use`, six in `pre-invocation`.
#[test]
fn each_moment_has_its_own_deadline() -> TestResult {
    let (sandbox, app) = ready()?;
    let (out, took) = hook_with_open_input(&sandbox, "pre-tool-use", "bo", &app, None)?;
    assert!(agy::is_allow(&out)?, "{out:?}");
    assert!((4_500..8_000).contains(&took), "pre-tool-use {took}");
    let (out, took) = hook_with_open_input(&sandbox, "pre-invocation", "bo", &app, None)?;
    assert!(agy::is_empty(&out)?, "{out:?}");
    assert!((5_500..9_000).contains(&took), "pre-invocation {took}");
    Ok(())
}
