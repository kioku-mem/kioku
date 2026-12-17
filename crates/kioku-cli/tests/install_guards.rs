//! Hooks of Kioku written by hand inside a line of the terminal: the line starts with guards (`[ ... ] || { ...; exit 0; }`)
//! and the program goes in quotes with a variable inside. `kioku admin install` knows them as a Kioku that it did not put, and
//! knows a line that starts something else beside them. Each test starts the executable from outside, with a throwaway `HOME`
//! and programs that the test makes, which leave a mark if they are ever started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/undo.rs"]
mod undo;

use harness::{Out, TestResult};
use machine::{Machine, SETTINGS, text, world};
use serde_json::{Value, json};
use std::error::Error;
use undo::{commands, parsed, put_json, state};

/// What the variables of who calls start in a command that the installer wrote.
const OURS: &str = "KIOKU_AGENT=bo KIOKU_HOME=";
const FOREIGN: &str = "has hooks of a Kioku that this installer did not put";
const MIXED: &str = "has entries that hold a hook of Kioku together with other commands";
/// What the hint says when no foreign hook sets who calls.
const WHO: &str = "with --adopt the installer writes who calls into each hook";
/// What the hint adds when the file also holds the env of the session.
const ENV: &str = "into each hook and into env of the settings, which reaches the whole session";
const ROOT_SET: &str = r#"[ -n "$HOUSE_ROOT" ] || { echo 'HOUSE_ROOT is not set: open this session with the launcher.' >&2; exit 2; }"#;
const AGENT_SET: &str = r#"[ -n "$KIOKU_AGENT" ] || { cat >/dev/null; exit 0; }"#;
const ATTENDED: &str = r#"[ "${TOOL_ATTENDED:-}" != 0 ] || { cat >/dev/null; exit 0; }"#;
const PROGRAM: &str = r#""$HOUSE_ROOT/.tools/kioku/current/kioku""#;
const ANSWER: &str = r#" || printf '%s\n' '{"systemMessage":"Kioku does not answer"}'"#;
const EXPORT: &str = r#"{ [ -n "$CLAUDE_ENV_FILE" ] && id="$(sed -n -E 's/.*"session_id" *: *"([A-Za-z0-9_-]{1,128})".*/\1/p' | head -n 1)" && [ -n "$id" ] && printf 'export KIOKU_SESSION=%s\n' "$id" >> "$CLAUDE_ENV_FILE"; } 2>/dev/null; exit 0"#;
const CHECK: &str = r#"python3 "$HOUSE_ROOT/guards/check.py""#;
const ATTACH: &str = r#"bash "$HOUSE_ROOT/old/hooks/attach.sh" core"#;
/// The moments that the installer writes a hook for.
const MOMENTS: [&str; 7] = [
    "session-start",
    "session-start-compact",
    "session-env",
    "session-end",
    "stop",
    "user-prompt-submit",
    "post-tool-batch",
];

fn group(matcher: Option<&str>, command: &str) -> Value {
    let mut group = json!({"hooks": [{"type": "command", "command": command, "timeout": 10}]});
    if let (Some(text), Some(object)) = (matcher, group.as_object_mut()) {
        object.insert("matcher".to_owned(), json!(text));
    }
    group
}

/// The line of a moment, with the guards before it; `who` goes before the program.
fn kioku(who: &str, moment: &str) -> String {
    let tail = if moment == "session-start" {
        ANSWER
    } else {
        ""
    };
    format!("{AGENT_SET}; {ATTENDED}; {ROOT_SET}; {who}{PROGRAM} hook claude-code {moment}{tail}")
}

fn owner(tail: &str) -> String {
    format!("{ROOT_SET}; {CHECK}{tail}")
}

fn attach() -> String {
    format!(
        r#"[ -z "$KIOKU_AGENT" ] && [ -n "$OLD_AGENT" ] || {{ cat >/dev/null; exit 0; }}; {ROOT_SET}; {ATTACH}"#
    )
}

/// The hooks of a house set up by hand: the six moments of Kioku, each alone in its group, a line that leaves the session in
/// the terminal, three hooks of the owner and five lines of another script.
fn house(who: &str) -> Value {
    let line = |moment: &str| kioku(who, moment);
    json!({
        "PreToolUse": [group(Some("Bash|Edit"), &owner(" || exit 2"))],
        "SessionStart": [
            group(Some("compact"), &attach()),
            group(Some("startup|clear"), &line("session-start")),
            group(Some("compact"), &line("session-start-compact")),
            group(None, &format!("{AGENT_SET}; {EXPORT}")),
        ],
        "PostToolBatch": [group(None, &attach()), group(None, &line("post-tool-batch")), group(None, &owner(""))],
        "UserPromptSubmit": [group(None, &attach()), group(None, &line("user-prompt-submit"))],
        "SessionEnd": [group(None, &attach()), group(None, &line("session-end"))],
        "Stop": [group(None, &attach()), group(None, &line("stop")), group(None, &owner(""))],
    })
}

/// A machine with Claude Code whose settings hold `hooks`.
fn with_hooks(hooks: &Value) -> Result<Machine, Box<dyn Error>> {
    let machine = Machine::new(&["claude"])?;
    put_json(
        &machine.user().join(SETTINGS),
        &json!({"model": "x", "hooks": hooks}),
    )?;
    Ok(machine)
}

/// The commands of the settings that start a hook of Kioku for Claude Code.
fn kioku_calls(value: &Value) -> Vec<String> {
    commands(value)
        .into_iter()
        .filter(|command| command.contains(" hook claude-code "))
        .collect()
}

fn refused_with(out: &Out, machine: &Machine, cause: &str) {
    let said = format!("kioku: {} {cause}", text(&machine.user().join(SETTINGS)));
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(out.stderr.starts_with(&said), "{out:?}");
}

// A house whose hooks of Kioku start with guards and quote the program is a Kioku that the installer did not put: the plan
// and the run with `--yes` are refused, count the six lines, print none of them and change nothing.
#[test]
fn guarded_hooks_of_a_house_set_up_by_hand_are_foreign() -> TestResult {
    let machine = with_hooks(&house(""))?;
    let user = machine.user();
    let before = world(&[&user])?;
    for args in [&["--agent", "bo"][..], &["--agent", "bo", "--yes"][..]] {
        let out = machine.install(args)?;
        refused_with(&out, &machine, &format!("{FOREIGN}: 6 found"));
        assert!(
            out.stderr.contains("hint: run again with --adopt"),
            "{out:?}"
        );
        assert!(!out.all().contains("HOUSE_ROOT"), "a command was printed");
        assert_eq!(world(&[&user])?, before);
    }
    assert!(!state(&user).exists());
    assert!(!user.join("started").exists(), "a tool was started");
    Ok(())
}

// With `--adopt` the six lines are replaced by the hooks of the installer, one for each moment, and everything else of the
// house stays as it was: the hooks of the owner, the line that leaves the session and the lines of the other script.
#[test]
fn adopt_replaces_the_guarded_hooks_and_leaves_the_rest_of_the_house() -> TestResult {
    let hooks = house("");
    let machine = with_hooks(&hooks)?;
    let user = machine.user();
    let out = machine.install(&["--agent", "bo", "--adopt", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("| adopt 6 hooks |"), "{out:?}");
    let after = parsed(&user.join(SETTINGS))?;
    let calls = kioku_calls(&after);
    assert_eq!(calls.len(), MOMENTS.len(), "{after}");
    assert!(calls.iter().all(|call| call.starts_with(OURS)), "{after}");
    let events = hooks.as_object().ok_or("no object")?;
    let mut kept = 0;
    for (event, groups) in events {
        let now = after
            .pointer(&format!("/hooks/{event}"))
            .and_then(Value::as_array);
        let now = now.ok_or("an event was lost")?;
        for one in groups.as_array().ok_or("no list")? {
            if kioku_calls(one).is_empty() {
                assert!(now.contains(one), "{event}: {one}");
                kept += 1;
            }
        }
    }
    assert_eq!(
        kept, 9,
        "three of the owner, one of the session and five of the script"
    );
    Ok(())
}

// What only names `kioku hook` inside quotes is a text, not a command: the line is not a hook of Kioku, and the installer adds
// its own set beside it as it does for any hook of the user.
#[test]
fn what_is_in_quotes_is_not_a_command() -> TestResult {
    let words = [
        r#"[ -n "$X" ] || echo "a; kioku hook claude-code stop""#,
        "printf '%s\\n' 'kioku hook claude-code stop && exit 0'",
    ];
    let groups: Vec<Value> = words.iter().map(|line| group(None, line)).collect();
    let machine = with_hooks(&json!({"Stop": groups}))?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.all().contains("adopt"), "{out:?}");
    let after = commands(&parsed(&machine.user().join(SETTINGS))?);
    for line in words {
        assert!(after.iter().any(|found| found == line), "{line}");
    }
    assert_eq!(
        after.iter().filter(|c| c.starts_with(OURS)).count(),
        MOMENTS.len()
    );
    Ok(())
}

// A line with a quote that is not closed is not understood, so it is not a hook of Kioku: the shell would not run it.
#[test]
fn a_quote_that_is_not_closed_is_not_a_hook() -> TestResult {
    let line = "/opt/kioku hook claude-code stop 'not closed";
    let machine = with_hooks(&json!({"Stop": [group(None, line)]}))?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.all().contains("adopt"), "{out:?}");
    let after = commands(&parsed(&machine.user().join(SETTINGS))?);
    assert!(after.iter().any(|found| found == line), "{after:?}");
    Ok(())
}

// A line that starts a hook of Kioku and another program that is not a guard is refused with and without `--adopt`, as an
// entry that mixes a hook of Kioku with other commands, and the file is left as it was.
#[test]
fn a_line_that_starts_another_program_beside_kioku_is_refused() -> TestResult {
    let line = format!("{ROOT_SET}; {CHECK}; {PROGRAM} hook claude-code stop");
    let machine = with_hooks(&json!({"Stop": [group(None, &line)]}))?;
    let before = world(&[&machine.user()])?;
    for args in [
        &["--agent", "bo", "--yes"][..],
        &["--agent", "bo", "--adopt", "--yes"][..],
    ] {
        let out = machine.install(args)?;
        refused_with(&out, &machine, &format!("{MIXED}: 1 found"));
        assert_eq!(world(&[&machine.user()])?, before, "{args:?}");
    }
    Ok(())
}

// When no foreign hook of the file sets `KIOKU_AGENT`, who calls comes from outside (a launcher), and the hint says that
// `--adopt` makes the installer write who calls into each hook, and into env of the settings of Claude Code, which reaches the
// whole session; the hooks of Antigravity have no env, so their hint does not name it. When the hooks set it, the hint does
// not say it.
#[test]
fn the_hint_warns_when_no_foreign_hook_sets_who_calls() -> TestResult {
    let machine = Machine::new(&["claude", "agy"])?;
    let user = machine.user();
    put_json(&user.join(SETTINGS), &json!({"hooks": house("")}))?;
    let gemini = format!("{AGENT_SET}; {PROGRAM} hook antigravity stop");
    let hooks = json!({"x": {"Stop": [{"type": "command", "command": gemini}]}});
    put_json(&user.join(".gemini/config/hooks.json"), &hooks)?;
    let out = machine.install(&["--agent", "bo"])?;
    refused_with(&out, &machine, &format!("{FOREIGN}: 6 found"));
    let lines = |text: &str| {
        out.stderr
            .lines()
            .filter(|line| line.contains(text))
            .count()
    };
    assert_eq!(lines(WHO), 2, "{out:?}");
    assert_eq!(lines(ENV), 1, "{out:?}");

    let machine = with_hooks(&house("KIOKU_AGENT=ana "))?;
    let out = machine.install(&["--agent", "bo"])?;
    refused_with(&out, &machine, &format!("{FOREIGN}: 6 found"));
    assert!(!out.stderr.contains(WHO), "{out:?}");
    Ok(())
}

// The script of the first version counts too when a shell starts it, with guards before it or without; a shell that starts
// another script, and a command that only prints the name, do not.
#[test]
fn the_first_version_counts_when_a_shell_starts_it() -> TestResult {
    let counts = [
        "bash /old/kioku.sh stop",
        r#"[ -n "$X" ] || exit 0; sh "/old/kioku.sh" start"#,
        r#"[ -n "$X" ] || { cat >/dev/null; exit 0; }; /old/kioku.sh end"#,
    ];
    let not = ["bash /old/other.sh kioku.sh", "echo bash /old/kioku.sh"];
    let groups: Vec<Value> = counts
        .iter()
        .chain(&not)
        .map(|line| group(None, line))
        .collect();
    let machine = with_hooks(&json!({"Stop": groups}))?;
    let before = world(&[&machine.user()])?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    let old = "has hooks of the first version of Kioku (commands that start kioku.sh): 3 found";
    refused_with(&out, &machine, old);
    assert_eq!(world(&[&machine.user()])?, before);
    Ok(())
}
