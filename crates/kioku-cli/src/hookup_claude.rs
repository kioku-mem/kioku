//! The settings of Claude Code: one group of hooks for each moment of its table, with the event that the table gives, the
//! matcher that limits the moments that share an event and the `timeout` of its row, plus the group that leaves the
//! session in the terminal of the agent and the block for the program for assistants.

use crate::admin_hookup::{
    FIRST_VERSION_NOTE, Setup, Shown, add_note, json_block, servers_block, timeout,
};
use crate::failure::Failure;
use crate::hook::Moment;
use crate::hook_claude_code::{NO_ANSWER, PLATFORM};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The platform in the words of the command line.
const NAME: &str = "claude-code";
/// The event that starts a session.
const START_EVENT: &str = "SessionStart";
/// What a person sees when the program is not found and the fallback speaks for the opening.
pub(crate) const FALLBACK_MESSAGE: &str = "Kioku does not answer, so this session goes without memory: the kioku program was not found or did not start";
/// The timeout of the group that leaves the session in the terminal: it only runs `sed` and `printf`.
const SESSION_TIMEOUT: u64 = 5;
/// The command that leaves `KIOKU_SESSION` in the terminal of the agent: Claude Code runs the lines that a hook of
/// `SessionStart` adds to the file of `CLAUDE_ENV_FILE` before each command of the terminal. Only an id that is a
/// session name (1 to 128 letters, digits, `-` and `_`) is written, so nothing that comes in the input is run.
pub(crate) const SESSION_COMMAND: &str = r#"{ [ -n "$CLAUDE_ENV_FILE" ] && id="$(sed -n -E 's/.*"session_id" *: *"([A-Za-z0-9_-]{1,128})".*/\1/p' | head -n 1)" && [ -n "$id" ] && printf 'export KIOKU_SESSION=%s\n' "$id" >> "$CLAUDE_ENV_FILE"; } 2>/dev/null; exit 0"#;

/// The matcher of a moment: only the opening has one. `session-start-compact` has none, so that it runs on every way
/// of starting and leaves the pointer from the process of the session to the session; it gives back the ladder only
/// after a compact.
fn matcher(moment: &str) -> Option<&'static str> {
    match moment {
        "session-start" => Some("startup|clear"),
        _ => None,
    }
}

/// Puts a command in single quotes for the shell, whatever it holds.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// What the model and the person read when the program is not found: the constant of the program and the fixed notice.
fn fallback_json() -> String {
    json!({
        "hookSpecificOutput": { "hookEventName": START_EVENT, "additionalContext": NO_ANSWER },
        "systemMessage": FALLBACK_MESSAGE,
    })
    .to_string()
}

/// The command of a moment. Only the opening answers when the program is missing, cannot start or has a moment written
/// wrong, so that the model reads the same text as when the house does not answer; the others fail where it is seen.
fn command_of(setup: &Setup<'_>, moment: &Moment) -> String {
    let command = setup.command(NAME, moment.name);
    if moment.name == "session-start" {
        format!("{command} || printf '%s\\n' {}", quoted(&fallback_json()))
    } else {
        command
    }
}

fn group(matcher: Option<&str>, command: &str, seconds: u64) -> Value {
    let mut group = Map::new();
    group.insert(
        "hooks".to_owned(),
        json!([{ "type": "command", "command": command, "timeout": seconds }]),
    );
    if let Some(text) = matcher {
        group.insert("matcher".to_owned(), Value::String(text.to_owned()));
    }
    Value::Object(group)
}

fn settings(setup: &Setup<'_>) -> Result<Value, Failure> {
    let mut events: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for moment in PLATFORM.moments {
        let seconds = timeout(NAME, moment.name)?;
        events.entry(moment.event).or_default().push(group(
            matcher(moment.name),
            &command_of(setup, moment),
            seconds,
        ));
    }
    events
        .entry(START_EVENT)
        .or_default()
        .push(group(None, SESSION_COMMAND, SESSION_TIMEOUT));
    Ok(json!({ "hooks": events }))
}

/// What Claude Code needs: the block `settings`, the block `mcp` when the program for assistants is there, and the notes.
pub(crate) fn show(setup: &Setup<'_>) -> Result<Shown, Failure> {
    let mut shown = Shown {
        blocks: vec![json_block(
            "settings",
            "~/.claude/settings.json for every project, .claude/settings.json for one project, or .claude/settings.local.json for you alone in one project",
            &settings(setup)?,
        )?],
        notes: vec![
            add_note("these groups to the hooks that settings.json already has"),
            FIRST_VERSION_NOTE.to_owned(),
            "the timeout of SessionEnd is 5 s and goes in settings.json and not in a plugin: Claude Code gives 1.5 s to all the hooks of SessionEnd and raises that only with the timeout of a settings file".to_owned(),
        ],
    };
    servers_block(
        setup,
        ".mcp.json in the root of the project (Claude Code asks the person to approve it the first time the project is opened)",
        &mut shown,
    )?;
    Ok(shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn setup(exe: &'static str) -> Setup<'static> {
        Setup {
            agent: "bo",
            home: "/h",
            exe,
            mcp: None,
        }
    }

    // a text with quotes comes out of the shell as it went in.
    #[test]
    fn a_quoted_text_comes_out_of_the_shell_as_it_went_in() {
        for text in ["plain", "it's", "''", "a \"b\" $c `d` \\e", "", "tab\there"] {
            let script = format!("printf '%s' {}", quoted(text));
            let out = Command::new("sh")
                .arg("-c")
                .arg(&script)
                .output()
                .expect("sh");
            assert_eq!(String::from_utf8_lossy(&out.stdout), text, "{text:?}");
        }
    }

    // only the opening has a fallback, and with a program that is not there it prints the one that the program would.
    #[test]
    fn only_the_opening_has_a_fallback_and_it_prints_the_constant() {
        for moment in PLATFORM.moments {
            let command = command_of(&setup("/nonexistent/kioku"), moment);
            assert_eq!(
                command.contains(" || printf "),
                moment.name == "session-start",
                "{}",
                moment.name
            );
            if moment.name == "session-start" {
                let out = Command::new("sh")
                    .arg("-c")
                    .arg(&command)
                    .output()
                    .expect("sh");
                assert!(out.status.success());
                let said = String::from_utf8_lossy(&out.stdout);
                assert!(said.ends_with('\n') && said.matches('\n').count() == 1);
                let value: Value = serde_json::from_str(said.trim_end()).expect("JSON");
                assert_eq!(value["hookSpecificOutput"]["additionalContext"], NO_ANSWER);
                assert_eq!(value["hookSpecificOutput"]["hookEventName"], "SessionStart");
                assert_eq!(value["systemMessage"], FALLBACK_MESSAGE);
            }
        }
    }

    // the group that leaves the session in the terminal is the last of `SessionStart`, has no matcher and its own timeout.
    #[test]
    fn the_group_of_the_session_is_last_and_has_no_matcher() {
        let value = settings(&setup("/x/kioku")).expect("settings");
        let start = value["hooks"]["SessionStart"].as_array().expect("a list");
        assert_eq!(start.len(), 3);
        let last = start.last().expect("a group");
        assert!(last.get("matcher").is_none());
        assert_eq!(last["hooks"][0]["command"], SESSION_COMMAND);
        assert_eq!(last["hooks"][0]["timeout"], SESSION_TIMEOUT);
    }
}
