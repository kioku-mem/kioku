//! The settings of `OpenCode`: `OpenCode` does not run a command at a moment, it loads plugins, so the hook is a plugin of
//! one file that runs `kioku hook opencode session-start` once for each session and puts the opening in the context of
//! every call to the model. The wait of the plugin is the `timeout` of the row of its moment.

use crate::admin_hookup::{Block, NO_MCP_NOTE, Setup, Shown, add_note, json_block, timeout};
use crate::failure::Failure;
use crate::hook_claude_code::NO_ANSWER;
use crate::hook_opencode::PLATFORM;
use serde_json::json;

/// The platform in the words of the command line.
const NAME: &str = "opencode";
/// The text of the plugin, with a mark where each constant goes.
const TEMPLATE: &str = include_str!("hookup_opencode_plugin.js");

/// A text as a literal of JavaScript, which is also one of JSON.
fn literal(text: &str) -> Result<String, Failure> {
    serde_json::to_string(text)
        .map_err(|error| Failure::refused(format!("cannot write the plugin: {error}")))
}

/// The plugin: the executable, the agent, the house, the wait and the text of the opening that failed, as constants at
/// the top, and the same lines for every house.
pub(crate) fn plugin(setup: &Setup<'_>) -> Result<String, Failure> {
    let moment = PLATFORM
        .moments
        .first()
        .ok_or_else(|| Failure::refused("the table of 'opencode' has no moment"))?;
    let wait = timeout(NAME, moment.name)?.saturating_mul(1000);
    Ok(TEMPLATE
        .replace("@EXE@", &literal(setup.exe)?)
        .replace("@AGENT@", &literal(setup.agent)?)
        .replace("@HOME@", &literal(setup.home)?)
        .replace("@WAIT@", &wait.to_string())
        .replace("@MISSING@", &literal(NO_ANSWER)?))
}

/// What `OpenCode` needs: the block `plugin`, the block `mcp` when the program for assistants is there, and the notes.
pub(crate) fn show(setup: &Setup<'_>) -> Result<Shown, Failure> {
    let mut shown = Shown {
        blocks: vec![Block {
            name: "plugin",
            place: "kioku/index.js, a folder named kioku with this file inside, in .opencode/plugins/ of a project or in ~/.config/opencode/plugins/ for every project",
            body: plugin(setup)?,
        }],
        notes: vec![
            add_note("the mcp block to the key mcp of opencode.jsonc and keep the plugin in its own folder kioku"),
            "not measured with OpenCode: the plugin and the shape of its hooks (context, ctx.location and event.system) are read from the documentation and were not run with OpenCode".to_owned(),
            "not measured: that OpenCode loads the plugin as the folder kioku with index.js and without Plugin.define, nor that ctx.location.directory is the folder of the project of each session (the documentation says it is the folder of the instance of the plugin)".to_owned(),
            "KIOKU_SESSION is not set in the terminal of OpenCode, because the hook of its terminal does not receive the session; this is not measured with OpenCode".to_owned(),
        ],
    };
    match setup.mcp {
        None => shown.notes.push(NO_MCP_NOTE.to_owned()),
        Some(command) => {
            let value = json!({ "mcp": { "servers": { "kioku": {
                "type": "local", "command": [command], "environment": setup.environment(),
            } } } });
            shown.blocks.push(json_block("mcp", "opencode.jsonc in the root of the project, or ~/.config/opencode/opencode.jsonc for every project", &value)?);
        }
    }
    Ok(shown)
}
