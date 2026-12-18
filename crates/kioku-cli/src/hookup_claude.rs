//! The settings of Claude Code: one group of hooks for each moment of its table, with the event that the table gives, the
//! matcher that limits the moments that share an event and the `timeout` of its row, and the block for the program for
//! assistants.

use crate::admin_hookup::{
    FIRST_VERSION_NOTE, Setup, Shown, add_note, json_block, servers_block, timeout,
};
use crate::failure::Failure;
use crate::hook_claude_code::PLATFORM;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The platform in the words of the command line.
const NAME: &str = "claude-code";

/// The matcher of a moment: only the opening has one. `session-start-compact` has none, so that it runs on every way
/// of starting and leaves the pointer from the process of the session to the session; it gives back the ladder only
/// after a compact. `session-env` has none either, so that the terminal has the session after a `resume` and a `fork`.
fn matcher(moment: &str) -> Option<&'static str> {
    match moment {
        "session-start" => Some("startup|clear"),
        _ => None,
    }
}

/// One group with the hook of a moment in the executable form: Claude Code starts `command` with `args` and no shell, on
/// every system, so the hook has no variable in front and no fallback after it.
fn group(matcher: Option<&str>, (exe, words): (&str, Vec<String>), seconds: u64) -> Value {
    let mut group = Map::new();
    group.insert(
        "hooks".to_owned(),
        json!([{ "type": "command", "command": exe, "args": words, "timeout": seconds }]),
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
            (setup.exe, setup.words(NAME, moment.name)),
            seconds,
        ));
    }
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

    fn setup() -> Setup<'static> {
        Setup {
            agent: "bo",
            home: Some("/h"),
            exe: "/x/kioku",
            mcp: None,
            hooks: true,
            opencode: crate::hookup_opencode::OpenCodeLine::V2,
        }
    }

    // the group that leaves the session in the terminal is the last of `SessionStart` and has no matcher.
    #[test]
    fn the_group_of_the_session_is_last_and_has_no_matcher() {
        let value = settings(&setup()).expect("settings");
        let start = value["hooks"]["SessionStart"].as_array().expect("a list");
        assert_eq!(start.len(), 3);
        let last = start.last().expect("a group");
        assert!(last.get("matcher").is_none());
        assert_eq!(last["hooks"][0]["command"], "/x/kioku");
        assert_eq!(last["hooks"][0]["args"][2], "session-env");
    }
}
