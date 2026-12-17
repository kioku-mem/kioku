//! The words of `kioku hook <platform> <event>`: two words and no option; a platform or a moment that does not exist is
//! refused with status 1 before the input is read and before the house is looked at, with the names that do exist
//! behind, and nothing is written. The names are exact.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::trace;
use harness::{Out, Sandbox, TestResult};
use hooks::{reply, start_input};
use tasks::ready;

const USAGE: &str =
    "kioku: usage: kioku hook <platform> <event> [--agent <name>] [--home <folder>]";

/// Runs `kioku hook <words>` as `bo`, with an input that would be a good one, and checks the status, that the standard
/// output is empty and that nothing was written. Returns what it said.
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
        .stdin(start_input(&sandbox.house()).as_bytes())
        .run()?;
    assert_eq!(out.code, code, "{words:?}: {out:?}");
    assert!(out.stdout.is_empty(), "{words:?}: {out:?}");
    assert_eq!(trace(sandbox)?, before, "{words:?} wrote something");
    Ok(out)
}

fn first_line(out: &Out) -> &str {
    out.stderr.lines().next().unwrap_or_default()
}

/// Every line after the first starts with `hint: `, there is at least one, and together they say `name`.
fn hints_say(out: &Out, name: &str) {
    let rest: Vec<&str> = out.stderr.lines().skip(1).collect();
    assert!(!rest.is_empty(), "{out:?}");
    for line in &rest {
        assert!(line.starts_with("hint: "), "{out:?}");
    }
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

// a word too few, a word too many, and an option are badly written commands: status 1, because a platform may take a 2
// for an order to stop.
#[test]
fn the_form_of_the_command_is_two_words() -> TestResult {
    let (sandbox, _) = ready()?;
    assert_eq!(first_line(&refused(&sandbox, 1, &[])?), USAGE);
    assert_eq!(first_line(&refused(&sandbox, 1, &["claude-code"])?), USAGE);
    assert_eq!(
        first_line(&refused(
            &sandbox,
            1,
            &["claude-code", "session-start", "extra"]
        )?),
        USAGE
    );
    assert_eq!(
        first_line(&refused(
            &sandbox,
            1,
            &["claude-code", "session-start", "--bogus"]
        )?),
        "kioku: unknown option --bogus"
    );
    assert_eq!(
        first_line(&refused(&sandbox, 1, &["--bogus"])?),
        "kioku: unknown option --bogus"
    );
    let known = refused(&sandbox, 1, &["claude-code", "session-start", "--all"])?;
    assert!(first_line(&known).contains("--all"), "{known:?}");
    Ok(())
}

// a platform or a moment that does not exist is status 1, with the names that do exist behind.
#[test]
fn a_name_that_does_not_exist_is_refused_with_the_names_that_do() -> TestResult {
    let (sandbox, _) = ready()?;
    let platform = refused(&sandbox, 1, &["zzplatform", "session-start"])?;
    assert_eq!(
        first_line(&platform),
        "kioku: unknown platform 'zzplatform'"
    );
    hints_say(&platform, "claude-code");
    let event = refused(&sandbox, 1, &["claude-code", "zzevent"])?;
    assert_eq!(
        first_line(&event),
        "kioku: unknown event 'zzevent' for platform 'claude-code'"
    );
    hints_say(&event, "session-start");
    Ok(())
}

// the names are exact: no other capital letter, no other separator, and not the names the platform uses inside.
#[test]
fn the_names_are_exact() -> TestResult {
    let (sandbox, _) = ready()?;
    for word in [
        "Claude-Code",
        "claude_code",
        "claude-code ",
        "CLAUDE-CODE",
        "claudecode",
    ] {
        let out = refused(&sandbox, 1, &[word, "session-start"])?;
        assert_eq!(
            first_line(&out),
            format!("kioku: unknown platform '{word}'")
        );
    }
    for word in [
        "SessionStart",
        "session_start",
        "Session-Start",
        "session-start ",
        "sessionstart",
        "",
    ] {
        let out = refused(&sandbox, 1, &["claude-code", word])?;
        assert_eq!(
            first_line(&out),
            format!("kioku: unknown event '{word}' for platform 'claude-code'")
        );
    }
    let good = sandbox
        .kioku(&["hook", "claude-code", "session-start"])
        .agent("bo")
        .stdin(start_input(&sandbox.house()).as_bytes())
        .run()?;
    reply(&good)?;
    Ok(())
}

// the names are judged before the house is looked at: with no house the refusal is the same, and it is not a house that
// does not answer.
#[test]
fn the_names_are_judged_before_the_house() -> TestResult {
    let (sandbox, _) = ready()?;
    for words in [["zzplatform", "session-start"], ["claude-code", "zzevent"]] {
        let with_house = refused(&sandbox, 1, &words)?;
        let mut args = vec!["hook"];
        args.extend_from_slice(&words);
        let without = sandbox
            .kioku(&args)
            .no_home()
            .dir(&sandbox.outside())
            .run()?;
        assert_eq!(without.code, 1, "{without:?}");
        assert!(without.stdout.is_empty(), "{without:?}");
        assert_eq!(without.stderr, with_house.stderr);
    }
    Ok(())
}

// what a person types is data: a line break or an escape in a name does not make another line, another hint or a
// control byte.
#[test]
fn a_name_with_a_line_break_or_an_escape_does_not_make_another_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let plain_one = refused(&sandbox, 1, &["zzplatform", "session-start"])?;
    let lines = plain_one.stderr.lines().count();
    let broken = refused(&sandbox, 1, &["zz\nhint: fake", "session-start"])?;
    assert_eq!(broken.stderr.lines().count(), lines, "{broken:?}");
    assert!(
        !broken
            .stderr
            .lines()
            .any(|line| line.starts_with("hint: fake")),
        "{broken:?}"
    );
    plain(&broken);
    plain(&refused(&sandbox, 1, &["claude-code", "zz\u{1b}[31m"])?);
    plain(&refused(&sandbox, 1, &["claude-code", "zz\nhint: fake"])?);
    Ok(())
}
