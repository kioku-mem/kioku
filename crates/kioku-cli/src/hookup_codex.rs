//! The settings of Codex: the hooks of its table in `hooks.json`, one group for each moment with the event that the table
//! gives, the matcher of the opening and the `timeout` of its row; and the server for assistants as the block of TOML
//! that goes at the end of `config.toml`. Each hook is a line that a shell runs: the program and the house in double
//! quotes and the words of `kioku hook`, with nothing in front and nothing after; on Windows the line begins with
//! `call `, as the lines of Antigravity do. Codex runs a new or changed hook only once the person trusts it with `/hooks`.

use crate::admin_hookup::{
    Block, NO_MCP_NOTE, Setup, Shown, add_note, ascii_escaped, json_block, timeout,
};
use crate::failure::Failure;
use crate::hook::Moment;
use crate::hook_codex::PLATFORM;
use crate::hookup_trust::quoted;
use crate::install_toml;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The platform in the words of the command line.
const NAME: &str = "codex";
/// The opening runs when a session starts or is cleared; the other moment of `SessionStart` has no matcher, so that it
/// runs on every start and gives back the ladder after a compact.
const OPENING: (&str, &str) = ("session-start", "startup|clear");
/// The note that says how the hooks are trusted.
pub(crate) const TRUST_NOTE: &str = "Codex runs a new or changed hook only once it is trusted: open Codex and approve the hooks of Kioku with /hooks";

/// The line of a moment: the program in double quotes, the words of `kioku hook`, who calls and, when it is written, the
/// house in double quotes; on Windows the line begins with `call `.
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

/// The value of `hooks.json`: one group for each moment, under the event of its row.
fn hooks(setup: &Setup<'_>) -> Result<Value, Failure> {
    let mut events: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for moment in PLATFORM.moments {
        let command = line_for(setup, moment, cfg!(windows))?;
        let hook = json!({ "type": "command", "command": command, "timeout": timeout(NAME, moment.name)? });
        let mut group = Map::new();
        if moment.name == OPENING.0 {
            group.insert("matcher".to_owned(), Value::from(OPENING.1));
        }
        group.insert("hooks".to_owned(), json!([hook]));
        events
            .entry(moment.event)
            .or_default()
            .push(Value::Object(group));
    }
    Ok(json!({ "hooks": events }))
}

/// The server for assistants of Codex, with its program and its environment, when it is next to the executable.
pub(crate) fn server(setup: &Setup<'_>) -> Option<Value> {
    setup
        .mcp
        .map(|command| json!({ "command": command, "args": [], "env": setup.environment() }))
}

/// The block of TOML of the server, as the installer writes it at the end of `config.toml`.
fn mcp_block(server: &Value) -> Result<Block, Failure> {
    let text = install_toml::block(server)
        .ok_or_else(|| Failure::refused("cannot write the block mcp of codex"))?;
    Ok(Block {
        name: "mcp",
        place: "~/.codex/config.toml ($CODEX_HOME/config.toml), at the end of the file",
        body: ascii_escaped(&text),
    })
}

/// What Codex needs: the block `hooks`, the block `mcp` when the program for assistants is there, and the notes.
pub(crate) fn show(setup: &Setup<'_>) -> Result<Shown, Failure> {
    let mut shown = Shown {
        blocks: vec![json_block(
            "hooks",
            "~/.codex/hooks.json ($CODEX_HOME/hooks.json) for every project, or .codex/hooks.json in one trusted project",
            &hooks(setup)?,
        )?],
        notes: vec![
            add_note("these groups to the hooks that hooks.json already has"),
            TRUST_NOTE.to_owned(),
            "set memories = false under [features] of config.toml, so that Codex keeps no memory of its own".to_owned(),
        ],
    };
    if let Some(found) = server(setup) {
        shown.blocks.push(mcp_block(&found)?);
    }
    shown.notes.extend([
        "measured with codex-cli 0.179.0: SessionStart and UserPromptSubmit take hookSpecificOutput.additionalContext".to_owned(),
        "Stop answers with decision block and a reason, which Codex reads as the next prompt, as its documentation says; this is not measured with Codex".to_owned(),
    ]);
    if setup.mcp.is_none() {
        shown.notes.push(NO_MCP_NOTE.to_owned());
    }
    Ok(shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hookup_opencode::OpenCodeLine;

    fn setup(home: Option<&'static str>) -> Setup<'static> {
        Setup {
            agent: "bo",
            home,
            exe: "/x/a b/kioku",
            mcp: Some("/x/a b/kioku-mcp"),
            hooks: true,
            opencode: OpenCodeLine::V2,
        }
    }

    // the line has the program and the house in double quotes, and on Windows it begins with `call `.
    #[test]
    fn the_line_quotes_the_program_and_the_house() {
        let moment = PLATFORM.moments.first().expect("a moment");
        let with = setup(Some("/h/my house"));
        assert_eq!(
            line_for(&with, moment, false).expect("a line"),
            "\"/x/a b/kioku\" hook codex session-start --agent bo --home \"/h/my house\""
        );
        assert_eq!(
            line_for(&setup(None), moment, true).expect("a line"),
            "call \"/x/a b/kioku\" hook codex session-start --agent bo"
        );
        let odd = Setup {
            home: Some("/h/a\"b"),
            ..setup(None)
        };
        assert!(line_for(&odd, moment, false).is_err());
    }

    // the opening is the only group with a matcher, the moment after a compact follows it under SessionStart, and each
    // hook is {type, command, timeout} with the timeout of its row.
    #[test]
    fn the_groups_have_their_events_and_the_opening_its_matcher() {
        let value = hooks(&setup(None)).expect("hooks");
        let start = value["hooks"]["SessionStart"].as_array().expect("a list");
        assert_eq!(start.len(), 2);
        assert_eq!(
            start.first().map(|g| g["matcher"].clone()),
            Some(Value::from("startup|clear"))
        );
        assert!(start.get(1).is_some_and(|g| g.get("matcher").is_none()));
        for (event, seconds) in [("UserPromptSubmit", 10), ("Stop", 10)] {
            let groups = value["hooks"][event].as_array().expect("a list");
            assert_eq!(groups.len(), 1, "{event}");
            let hook = &groups.first().expect("a group")["hooks"][0];
            assert_eq!(hook["type"], "command");
            assert_eq!(hook["timeout"], seconds);
            assert!(groups.first().is_some_and(|g| g.get("matcher").is_none()));
        }
    }

    // the server is the block of TOML that the installer writes, and without the program for assistants there is none and
    // a note says so last.
    #[test]
    fn the_server_is_the_block_of_toml_of_the_installer() {
        let shown = show(&setup(None)).expect("shown");
        let names: Vec<&str> = shown.blocks.iter().map(|block| block.name).collect();
        assert_eq!(names, ["hooks", "mcp"]);
        let found = server(&setup(None)).expect("a server");
        let mcp = shown.blocks.last().expect("a block");
        assert_eq!(Some(mcp.body.clone()), install_toml::block(&found));
        let bare = Setup {
            mcp: None,
            ..setup(None)
        };
        let shown = show(&bare).expect("shown");
        assert_eq!(shown.blocks.len(), 1);
        assert_eq!(shown.notes.last().map(String::as_str), Some(NO_MCP_NOTE));
    }
}
