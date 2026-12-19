//! `kioku hook <platform> <event> --agent <name> --home <house>`: the command line of the hook says who calls and where
//! the house is, so that a setting starts the program with words and no variable in front. The two options win over
//! `KIOKU_AGENT` and `KIOKU_HOME`, as an assignment in front of the command did, and only `kioku hook` takes them.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use hooks::{START, brief_of, reply, start_input};
use serde_json::Value;
use std::error::Error;
use std::path::Path;
use tasks::ready;

/// The opening of `session-start` with `more` words after the moment, run in `dir` with the input of `input`.
fn opening(
    sandbox: &Sandbox,
    dir: &Path,
    input: &Path,
    more: &[&str],
) -> Result<Out, Box<dyn Error>> {
    let mut words = START.to_vec();
    words.extend_from_slice(more);
    sandbox
        .kioku(&words)
        .no_home()
        .dir(dir)
        .stdin(start_input(input).as_bytes())
        .run()
}

// with no variable, the agent and the house of the command line give the opening of that agent in that house, also when
// the hook runs outside the house.
#[test]
fn the_agent_and_the_house_of_the_command_line_give_the_opening() -> TestResult {
    let (sandbox, app) = ready()?;
    let house = sandbox.house().display().to_string();
    let (code, expected) = brief_of(&sandbox, "bo", &app)?;
    assert_eq!(code, 0);
    let out = opening(
        &sandbox,
        &sandbox.outside(),
        &app,
        &["--agent", "bo", "--home", &house],
    )?;
    let answer = reply(&out)?;
    assert_eq!(answer.context, expected);
    assert!(answer.message.is_none(), "{out:?}");
    Ok(())
}

// the command line wins over the environment: a variable that names another agent or a house that is not there changes
// nothing.
#[test]
fn the_command_line_wins_over_the_environment() -> TestResult {
    let (sandbox, app) = ready()?;
    let house = sandbox.house().display().to_string();
    let elsewhere = sandbox.root().join("not-there").display().to_string();
    let (_, expected) = brief_of(&sandbox, "bo", &app)?;
    let out = sandbox
        .kioku(&[&START[..], &["--agent", "bo", "--home", &house]].concat())
        .agent("zq9")
        .home_var(&elsewhere)
        .dir(&sandbox.outside())
        .stdin(start_input(&app).as_bytes())
        .run()?;
    assert_eq!(reply(&out)?.context, expected);
    Ok(())
}

// with neither the options nor the variables, the hook says what it always said when nobody calls.
#[test]
fn without_either_the_refusal_is_the_one_of_always() -> TestResult {
    let (sandbox, app) = ready()?;
    let out = opening(&sandbox, &app, &app, &[])?;
    let answer = reply(&out)?;
    assert_eq!(
        answer.context,
        "Kioku could not prepare the opening (it failed with code 2): this session runs without the opening of the memory, and the owner of the house does not know yet. Kioku may still answer: `kioku search <words>` and `kioku list` work even when the opening failed."
    );
    assert_eq!(
        answer.message.as_deref(),
        Some(
            "Kioku could not prepare the opening (code 2): kioku: KIOKU_AGENT is not set; the launcher must say who is calling"
        )
    );
    Ok(())
}

// the terminal of Antigravity gets the agent and the house of the command line of its hook, which has no variable.
#[test]
fn the_terminal_of_antigravity_gets_the_agent_and_the_house_of_the_command_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let house = sandbox.house().display().to_string();
    let out = sandbox
        .kioku(&[
            "hook",
            "antigravity",
            "pre-tool-use",
            "--agent",
            "bo",
            "--home",
            &house,
        ])
        .no_home()
        .dir(&sandbox.outside())
        .stdin(agy::tool_input(None, "kioku brief").as_bytes())
        .run()?;
    let answer = agy::line(&out)?;
    let rewritten = answer
        .pointer("/overwrite/CommandLine")
        .and_then(Value::as_str)
        .ok_or("the line was not rewritten")?;
    let expected = if cfg!(windows) {
        let escaped = house.replace('\'', "''");
        format!(
            "if (-not $env:KIOKU_AGENT) {{ $env:KIOKU_AGENT = 'bo' }}\nif (-not $env:KIOKU_HOME) {{ $env:KIOKU_HOME = '{escaped}' }}\nkioku brief"
        )
    } else {
        format!(
            "[ -n \"${{KIOKU_AGENT:-}}\" ] || export KIOKU_AGENT='bo'\n[ -n \"${{KIOKU_HOME:-}}\" ] || export KIOKU_HOME='{house}'\nkioku brief"
        )
    };
    assert_eq!(rewritten, expected);
    Ok(())
}

// only `kioku hook` takes the two options, and an empty one is refused before anything runs.
#[test]
fn only_the_hook_takes_them_and_not_empty() -> TestResult {
    let (sandbox, app) = ready()?;
    for option in ["--agent", "--home"] {
        let out = sandbox.kioku(&["brief", option, "bo"]).agent("bo").run()?;
        assert_eq!(out.code, 2, "{out:?}");
        assert!(
            out.stderr
                .starts_with(&format!("kioku: unknown option {option}")),
            "{out:?}"
        );
        let empty = opening(&sandbox, &app, &app, &[option, ""])?;
        assert_eq!(empty.code, 1, "{empty:?}");
        assert!(empty.stdout.is_empty(), "{empty:?}");
        let name = option.trim_start_matches('-');
        assert!(
            empty
                .stderr
                .starts_with(&format!("kioku: the option --{name} is empty")),
            "{empty:?}"
        );
    }
    Ok(())
}

// an option with no value, or given twice, exits with 1 and not with 2, which Claude Code takes for an order to stop: settings
// written by a newer program must not stop every message of the person. The words are in `agy_names`.
#[test]
fn an_option_that_is_not_understood_does_not_stop_the_tool() -> TestResult {
    let (sandbox, app) = ready()?;
    for more in [&["--agent"][..], &["--home=1", "--home=2"]] {
        let out = opening(&sandbox, &app, &app, more)?;
        assert_eq!((out.code, out.stdout.as_str()), (1, ""), "{more:?} {out:?}");
        assert!(out.stderr.starts_with("kioku: "), "{more:?} {out:?}");
    }
    Ok(())
}
