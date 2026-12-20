//! The words of `kioku hook antigravity <moment>`: the platform and its four moments are exact names; any other word is
//! refused with status 1 before the input is read and before the house is looked at, with the names that exist behind,
//! and nothing is written. The moments that the platform has but this program has nothing to say in do not exist.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{CHAT, chat_input, hook, is_allow, is_empty, tool_input};
use brief_help::trace;
use harness::{Out, Sandbox, TestResult};
use hooks::{reply, start_input};
use tasks::ready;

const USAGE: &str =
    "kioku: usage: kioku hook <platform> <event> [--agent <name>] [--home <folder>]";

/// Runs `kioku hook <words>` as `bo` with a good input, and checks the status, the empty standard output and that nothing
/// was written.
fn refused(
    sandbox: &Sandbox,
    code: i32,
    words: &[&str],
) -> Result<Out, Box<dyn std::error::Error>> {
    let before = trace(sandbox)?;
    let mut args = vec!["hook"];
    args.extend_from_slice(words);
    let out = sandbox
        .kioku(&args)
        .agent("bo")
        .stdin(tool_input(Some(CHAT), "ls").as_bytes())
        .run()?;
    assert_eq!(out.code, code, "{words:?}: {out:?}");
    assert!(out.stdout.is_empty(), "{words:?}: {out:?}");
    assert_eq!(trace(sandbox)?, before, "{words:?} wrote something");
    Ok(out)
}

fn first_line(out: &Out) -> &str {
    out.stderr.lines().next().unwrap_or_default()
}

/// The lines after the first start with `hint: `, there is at least one, and together they say `name`.
fn hints_say(out: &Out, name: &str) {
    let rest: Vec<&str> = out.stderr.lines().skip(1).collect();
    assert!(!rest.is_empty(), "{out:?}");
    assert!(
        rest.iter().all(|line| line.starts_with("hint: ")),
        "{out:?}"
    );
    assert!(rest.join("\n").contains(name), "{out:?}");
}

fn plain(out: &Out) {
    assert!(
        out.stderr
            .bytes()
            .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
        "a control byte or a letter that is not ASCII: {out:?}"
    );
}

// a word too few, a word too many, and an option are badly written commands: status 1, as for any command line of a hook
// that is not understood, because a platform may take a 2 for an order to stop.
#[test]
fn the_form_of_the_command_is_two_words() -> TestResult {
    let (sandbox, _) = ready()?;
    assert_eq!(first_line(&refused(&sandbox, 1, &["antigravity"])?), USAGE);
    assert_eq!(
        first_line(&refused(
            &sandbox,
            1,
            &["antigravity", "pre-tool-use", "extra"]
        )?),
        USAGE
    );
    assert_eq!(
        first_line(&refused(
            &sandbox,
            1,
            &["antigravity", "pre-tool-use", "--bogus"]
        )?),
        "kioku: unknown option --bogus"
    );
    Ok(())
}

// a moment that does not exist is status 1, and the hints say the four names that do exist.
#[test]
fn a_moment_that_does_not_exist_is_refused_with_the_four_that_do() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = refused(&sandbox, 1, &["antigravity", "zzevent"])?;
    assert_eq!(
        first_line(&out),
        "kioku: unknown event 'zzevent' for platform 'antigravity'"
    );
    for name in ["session-start", "pre-invocation", "pre-tool-use", "stop"] {
        hints_say(&out, name);
    }
    Ok(())
}

// the moments that the platform has and that this program has nothing to say in, and the names that the platform uses
// inside, do not exist; the names are exact.
#[test]
fn the_names_are_exact() -> TestResult {
    let (sandbox, _) = ready()?;
    for word in [
        "PreToolUse",
        "pre_tool_use",
        "Pre-Tool-Use",
        "pretooluse",
        "SessionStart",
        "session_start",
        "PreInvocation",
        "pre-invocation ",
        "Stop",
        "stop ",
        "post-tool-use",
        "post-invocation",
        "session-start-compact",
        "",
    ] {
        let out = refused(&sandbox, 1, &["antigravity", word])?;
        assert_eq!(
            first_line(&out),
            format!("kioku: unknown event '{word}' for platform 'antigravity'")
        );
    }
    for word in [
        "Antigravity",
        "AntiGravity",
        "agy",
        "gemini",
        "antigravity-cli",
        "antigravity_cli",
    ] {
        let out = refused(&sandbox, 1, &[word, "pre-tool-use"])?;
        assert_eq!(
            first_line(&out),
            format!("kioku: unknown platform '{word}'")
        );
    }
    let out = refused(&sandbox, 1, &["zzplatform", "pre-tool-use"])?;
    assert_eq!(first_line(&out), "kioku: unknown platform 'zzplatform'");
    hints_say(&out, "antigravity");
    hints_say(&out, "claude-code");
    Ok(())
}

// the names are judged before the house is looked at: with no house the refusal is the same.
#[test]
fn the_names_are_judged_before_the_house() -> TestResult {
    let (sandbox, _) = ready()?;
    let with_house = refused(&sandbox, 1, &["antigravity", "zzevent"])?;
    let without = sandbox
        .kioku(&["hook", "antigravity", "zzevent"])
        .no_home()
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(without.code, 1, "{without:?}");
    assert!(without.stdout.is_empty(), "{without:?}");
    assert_eq!(without.stderr, with_house.stderr);
    Ok(())
}

// what a person types is data: a line break or an escape in a name does not make another line or a control byte.
#[test]
fn a_name_with_a_line_break_or_an_escape_does_not_make_another_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let plain_one = refused(&sandbox, 1, &["antigravity", "zzevent"])?;
    let broken = refused(&sandbox, 1, &["antigravity", "zz\nhint: fake"])?;
    assert_eq!(
        broken.stderr.lines().count(),
        plain_one.stderr.lines().count()
    );
    assert!(
        !broken
            .stderr
            .lines()
            .any(|line| line.starts_with("hint: fake")),
        "{broken:?}"
    );
    plain(&broken);
    plain(&refused(&sandbox, 1, &["antigravity", "zz\u{1b}[31m"])?);
    Ok(())
}

// the moments that exist run, each with its own form, and the platform that was there before still runs.
#[test]
fn what_exists_runs_and_what_was_there_still_does() -> TestResult {
    let (sandbox, app) = ready()?;
    let out = hook(
        &sandbox,
        "pre-tool-use",
        None,
        &sandbox.outside(),
        tool_input(Some(CHAT), "ls").as_bytes(),
    )?;
    assert!(is_allow(&out)?, "{out:?}");
    let out = hook(
        &sandbox,
        "pre-invocation",
        Some("bo"),
        &app,
        chat_input("PreInvocation", &app, CHAT, "").as_bytes(),
    )?;
    assert!(is_empty(&out)?, "{out:?}");
    let out = hook(
        &sandbox,
        "session-start",
        Some("bo"),
        &sandbox.outside(),
        chat_input("SessionStart", &app, CHAT, "").as_bytes(),
    )?;
    assert!(out.stdout.contains("injectSteps"), "{out:?}");
    let out = hook(
        &sandbox,
        "stop",
        Some("bo"),
        &app,
        chat_input("Stop", &app, CHAT, "").as_bytes(),
    )?;
    assert!(is_empty(&out)?, "{out:?}");
    let claude = sandbox
        .kioku(&["hook", "claude-code", "session-start"])
        .agent("bo")
        .stdin(start_input(&app).as_bytes())
        .run()?;
    reply(&claude)?;
    Ok(())
}
