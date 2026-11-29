//! The settings of Antigravity: one group of hooks named `kioku`, with the event of each moment of its table, the
//! `timeout` of its row and, in each command, an answer for the case that the program cannot answer: the platform takes
//! silence for a no, and a program that is missing or a moment written wrong would leave the agent without a terminal.

use crate::admin_hookup::{
    FIRST_VERSION_NOTE, Setup, Shown, add_note, json_block, servers_block, timeout,
};
use crate::failure::Failure;
use crate::hook::Moment;
use crate::hook_antigravity::{PLATFORM, allow};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The platform in the words of the command line.
const NAME: &str = "antigravity";
/// The moment that looks at a terminal command, which is the one that has a matcher and a different answer.
const TOOL_MOMENT: &str = "pre-tool-use";
/// The only tool that the moment looks at.
const TOOL_MATCHER: &str = "run_command";
/// What is said when the program is missing, in the moments that do not decide anything.
const EMPTY_ANSWER: &str = "{}";

/// The answer that stands in for the program: the one that lets a terminal command run, or an empty one.
fn fallback(moment: &Moment) -> String {
    if moment.name == TOOL_MOMENT {
        allow().to_string()
    } else {
        EMPTY_ANSWER.to_owned()
    }
}

fn hook_of(setup: &Setup<'_>, moment: &Moment) -> Result<Value, Failure> {
    let command = format!(
        "{} || printf '{}'",
        setup.command(NAME, moment.name),
        fallback(moment)
    );
    Ok(json!({ "type": "command", "command": command, "timeout": timeout(NAME, moment.name)? }))
}

fn hooks(setup: &Setup<'_>) -> Result<Value, Failure> {
    let mut events: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for moment in PLATFORM.moments {
        let hook = hook_of(setup, moment)?;
        let entry = if moment.name == TOOL_MOMENT {
            json!({ "matcher": TOOL_MATCHER, "hooks": [hook] })
        } else {
            hook
        };
        events.entry(moment.event).or_default().push(entry);
    }
    Ok(json!({ "kioku": events }))
}

/// What Antigravity needs: the block `hooks`, the block `mcp` when the program for assistants is there, and the notes.
pub(crate) fn show(setup: &Setup<'_>) -> Result<Shown, Failure> {
    let mut shown = Shown {
        blocks: vec![json_block(
            "hooks",
            "~/.gemini/config/hooks.json for every workspace, or .agents/hooks.json in one workspace",
            &hooks(setup)?,
        )?],
        notes: vec![
            add_note("the kioku group to the hooks.json that already exists"),
            FIRST_VERSION_NOTE.to_owned(),
            "not measured with agy: what an empty object {} means in pre-tool-use and in pre-invocation, what allow does when the default policy would ask, and what allow does against an ask of the gate of the house".to_owned(),
        ],
    };
    servers_block(
        setup,
        "~/.gemini/config/mcp_config.json for every workspace, or .agents/mcp_config.json in one workspace",
        &mut shown,
    )?;
    Ok(shown)
}
