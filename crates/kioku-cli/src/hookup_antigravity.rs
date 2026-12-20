//! The settings of Antigravity: one group of hooks named `kioku`, with the event of each moment of its table and the
//! `timeout` of its row. Each command is a line that `sh` runs, and `cmd.exe` on Windows: the program and the house in
//! double quotes, which both read the same way, and the words of `kioku hook`, with nothing in front and nothing after.

use crate::admin_hookup::{
    FIRST_VERSION_NOTE, Setup, Shown, add_note, json_block, servers_block, timeout,
};
use crate::failure::Failure;
use crate::hook::Moment;
use crate::hook_antigravity::PLATFORM;
use crate::hookup_trust::quoted;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The platform in the words of the command line.
const NAME: &str = "antigravity";
/// The moment that looks at a terminal command, which is the one that has a matcher.
const TOOL_MOMENT: &str = "pre-tool-use";
/// The only tool that the moment looks at.
const TOOL_MATCHER: &str = "run_command";

/// The line of a moment: the program in double quotes, the words of `kioku hook`, who calls and, when it is written, the
/// house in double quotes. On Windows `cmd.exe /c` strips outer quotes when a command contains more than one quoted pair
/// (such as `--home "..."`), so Windows prefixes the line with `call `.
fn line(setup: &Setup<'_>, moment: &Moment) -> Result<String, Failure> {
    line_for(setup, moment, cfg!(windows))
}

fn line_for(setup: &Setup<'_>, moment: &Moment, windows: bool) -> Result<String, Failure> {
    let prefix = if windows { "call " } else { "" };
    let mut line = format!(
        "{prefix}{} hook {NAME} {} --agent {}",
        quoted("the executable path", setup.exe)?,
        moment.name,
        setup.agent
    );
    if let Some(home) = setup.home {
        line.push_str(" --home ");
        line.push_str(&quoted("the house path", home)?);
    }
    Ok(line)
}

fn hook_of(setup: &Setup<'_>, moment: &Moment) -> Result<Value, Failure> {
    let command = line(setup, moment)?;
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
/// Its hooks are lines of shell, so the program and the house have to fit between double quotes in one.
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
            "measured with agy 1.5.20: an empty object {} in pre-tool-use denies the command, and in pre-invocation it changes nothing".to_owned(),
            "measured with agy: allow leaves the decision to the permission policy, and a policy that asks still asks".to_owned(),
            "measured with agy 1.5.20: a hook that the platform kills at its timeout blocks the command; the hook of Kioku ends by itself before that and allows".to_owned(),
            "measured with agy 1.5.20: a deny of another hook wins over the allow of Kioku".to_owned(),
        ],
    };
    servers_block(
        setup,
        "~/.gemini/config/mcp_config.json for every workspace, or .agents/mcp_config.json in one workspace",
        &mut shown,
    )?;
    Ok(shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hookup_opencode::OpenCodeLine;

    // the group has one event for each moment of the table and no list of its own: `Stop` comes from the table, as a
    // flat list of one hook, and only `PreToolUse` has a matcher.
    #[test]
    fn the_events_come_from_the_table_of_moments() {
        let setup = Setup {
            agent: "bo",
            home: None,
            exe: "/usr/local/bin/kioku",
            mcp: None,
            hooks: true,
            opencode: OpenCodeLine::V2,
        };
        let value = hooks(&setup).expect("the hooks");
        let group = value["kioku"].as_object().expect("the group");
        let mut events: Vec<&str> = PLATFORM.moments.iter().map(|moment| moment.event).collect();
        events.sort_unstable();
        assert_eq!(group.keys().map(String::as_str).collect::<Vec<_>>(), events);
        assert_eq!(
            value["kioku"]["Stop"],
            json!([{"type": "command", "command": "\"/usr/local/bin/kioku\" hook antigravity stop --agent bo", "timeout": 10}])
        );
        for (event, entries) in group {
            let entry = &entries[0];
            assert_eq!(
                entry.get("matcher").is_some(),
                event == "PreToolUse",
                "{event}"
            );
        }
    }

    #[test]
    fn windows_line_uses_call_prefix_for_cmd_exe_quoting() {
        let moment = PLATFORM.moments.first().expect("a moment");
        let setup = Setup {
            agent: "bo",
            home: Some("C:/work/ana/my house"),
            exe: "C:/work/ana/.local/bin/kioku.exe",
            mcp: None,
            hooks: true,
            opencode: OpenCodeLine::V2,
        };
        assert_eq!(
            line_for(&setup, moment, false).expect("unix line"),
            "\"C:/work/ana/.local/bin/kioku.exe\" hook antigravity session-start --agent bo --home \"C:/work/ana/my house\""
        );
        assert_eq!(
            line_for(&setup, moment, true).expect("windows line"),
            "call \"C:/work/ana/.local/bin/kioku.exe\" hook antigravity session-start --agent bo --home \"C:/work/ana/my house\""
        );
    }
}
