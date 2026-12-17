//! `kioku admin hookup <platform> --agent <name>`: says what to put in the settings of a platform so that it starts the
//! hooks and the program for assistants of Kioku, and where. It writes no file: what it shows is written by a person or
//! by a later step with permission. The moments, their events and their timeouts come from the tables of `kioku hook`.

use crate::admin::say;
use crate::failure::Failure;
use crate::hook::PLATFORMS;
use crate::hookup_antigravity as antigravity;
use crate::hookup_claude as claude;
use crate::hookup_opencode as opencode;
use crate::hookup_trust::{
    check_trusted, line_text, mcp_beside, plain, running_executable, trust_notes,
};
use kioku_core::{AgentKind, Store};
use serde_json::{Value, json};
use std::fmt::Write;
use std::path::Path;

/// What is written in every line of the settings: who starts the hooks, in which house and by which program.
pub(crate) struct Setup<'a> {
    /// The agent that the platform starts.
    pub(crate) agent: &'a str,
    /// The house, resolved.
    pub(crate) home: &'a str,
    /// The executable `kioku`, resolved.
    pub(crate) exe: &'a str,
    /// The program for assistants, resolved, when it is next to the executable.
    pub(crate) mcp: Option<&'a str>,
}

/// One block of what is shown: its name, where it goes and its text, which ends in a line break.
pub(crate) struct Block {
    pub(crate) name: &'static str,
    pub(crate) place: &'static str,
    pub(crate) body: String,
}

/// What a platform shows: its blocks, in order, and the notes.
pub(crate) struct Shown {
    pub(crate) blocks: Vec<Block>,
    pub(crate) notes: Vec<String>,
}

/// The note that says why there is no block for the program for assistants.
pub(crate) const NO_MCP_NOTE: &str = "kioku-mcp is not in the same folder as kioku, so there is no mcp block; put the program for assistants next to kioku and run this again";

impl Setup<'_> {
    /// The command of a moment: the two variables, the executable and the words of `kioku hook`.
    pub(crate) fn command(&self, platform: &str, moment: &str) -> String {
        format!(
            "KIOKU_AGENT={} KIOKU_HOME={} {} hook {platform} {moment}",
            self.agent, self.home, self.exe
        )
    }

    /// The two variables that the program for assistants needs in its environment.
    pub(crate) fn environment(&self) -> Value {
        json!({ "KIOKU_AGENT": self.agent, "KIOKU_HOME": self.home })
    }
}

/// The seconds that the platform waits for a moment, from the row of its table.
pub(crate) fn timeout(platform: &str, moment: &str) -> Result<u64, Failure> {
    PLATFORMS
        .iter()
        .find(|table| table.name == platform)
        .and_then(|table| table.moments.iter().find(|row| row.name == moment))
        .map(|row| row.hook_timeout)
        .ok_or_else(|| {
            Failure::refused(format!(
                "the table of '{platform}' has no moment '{moment}'"
            ))
        })
}

/// Makes the block of a text of JSON.
pub(crate) fn json_block(
    name: &'static str,
    place: &'static str,
    value: &Value,
) -> Result<Block, Failure> {
    let mut body = serde_json::to_string_pretty(value)
        .map_err(|error| Failure::refused(format!("cannot write the block {name}: {error}")))?;
    body.push('\n');
    Ok(Block { name, place, body })
}

/// The block `mcp` of the platforms that name their servers `mcpServers`, or the note that says it is missing.
pub(crate) fn servers_block(
    setup: &Setup<'_>,
    place: &'static str,
    shown: &mut Shown,
) -> Result<(), Failure> {
    match setup.mcp {
        None => shown.notes.push(NO_MCP_NOTE.to_owned()),
        Some(command) => {
            let value = json!({ "mcpServers": { "kioku": {
                "command": command, "args": [], "env": setup.environment(),
            } } });
            shown.blocks.push(json_block("mcp", place, &value)?);
        }
    }
    Ok(())
}

/// The note that every platform has: what is shown is added to what the person already has.
pub(crate) fn add_note(what: &str) -> String {
    format!("add {what}; do not replace the file")
}

/// The note of the platforms that had hooks in the first version of Kioku.
pub(crate) const FIRST_VERSION_NOTE: &str = "if the hooks of the first version of Kioku (the ones that start kioku.sh) are still in that file, take them out first or the opening arrives twice";

pub(crate) type Builder = fn(&Setup<'_>) -> Result<Shown, Failure>;

pub(crate) fn builder(platform: &str) -> Option<Builder> {
    match platform {
        "claude-code" => Some(claude::show),
        "antigravity" => Some(antigravity::show),
        "opencode" => Some(opencode::show),
        _ => None,
    }
}

/// The refusal of a platform that no table names, with the names of those that exist. Status 1, also from `kioku
/// hook`, whose status the platform reads.
pub(crate) fn unknown_platform(word: &str) -> Failure {
    let names: Vec<&str> = PLATFORMS.iter().map(|table| table.name).collect();
    Failure::refused(format!(
        "unknown platform '{}'\nhint: the platforms are {}",
        plain(word),
        names.join(", ")
    ))
}

/// The agent that the platform starts has to be registered and cannot be the owner: a setting cannot give the orders of
/// the owner to a model.
fn check_agent(store: &Store, agent: &str) -> Result<(), Failure> {
    let found = store
        .agents()?
        .into_iter()
        .find(|registered| registered.name == agent);
    match found.map(|registered| registered.kind) {
        None => Err(Failure::refused(format!(
            "agent '{}' is not registered; ask the owner to add it",
            plain(agent)
        ))),
        Some(AgentKind::Owner) => Err(Failure::refused(format!(
            "agent '{}' is the owner of the house; a platform has to start an agent that is not the owner\nhint: register one with `kioku admin agent add <name>` and give its name to --agent",
            plain(agent)
        ))),
        Some(_) => Ok(()),
    }
}

fn render(platform: &str, agent: &str, exe: &str, shown: &Shown) -> String {
    let mut text = format!(
        "hookup {platform} | agent {agent} | {} blocks\nexecutable {exe}\n",
        shown.blocks.len()
    );
    for block in &shown.blocks {
        writeln!(text, "block {} | {}", block.name, block.place).ok();
        text.push_str(&block.body);
        text.push_str("end block\n");
    }
    for note in &shown.notes {
        writeln!(text, "note: {note}").ok();
    }
    text
}

/// Shows the settings of a platform for an agent. The order of the checks is the one of the contract: the platform, the
/// agent, whether the program can be trusted and whether its paths fit in a line; the first refusal is the answer and
/// nothing is written.
///
/// # Errors
/// Returns a refusal for each check that fails.
pub(crate) fn run(
    (platform, agent): (&str, &str),
    home: &Path,
    store: &Store,
    out: &mut dyn std::io::Write,
) -> Result<(), Failure> {
    let (name, make) = PLATFORMS
        .iter()
        .find(|table| table.name == platform)
        .and_then(|table| builder(table.name).map(|make| (table.name, make)))
        .ok_or_else(|| unknown_platform(platform))?;
    check_agent(store, agent)?;
    let exe = running_executable()?;
    let mcp = mcp_beside(&exe)?;
    check_trusted(&exe, mcp.as_deref())?;
    let exe_text = line_text("the executable path", &exe)?;
    let mcp_text = mcp
        .as_deref()
        .map(|path| line_text("the kioku-mcp path", path))
        .transpose()?;
    let home = std::fs::canonicalize(home).map_err(|error| {
        Failure::no_home(format!(
            "cannot resolve the house: {}",
            plain(&error.to_string())
        ))
    })?;
    let home_text = line_text("the house path", &home)?;
    let setup = Setup {
        agent,
        home: &home_text,
        exe: &exe_text,
        mcp: mcp_text.as_deref(),
    };
    let mut shown = make(&setup)?;
    shown.notes.extend(trust_notes());
    say(out, &render(name, agent, &exe_text, &shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Setup<'static> {
        Setup {
            agent: "bo",
            home: "/h",
            exe: "/x/kioku",
            mcp: None,
        }
    }

    /// Every `command` that has a `timeout` next to it, at any depth.
    fn collect(value: &Value, found: &mut Vec<(String, u64)>) {
        match value {
            Value::Object(object) => {
                if let (Some(Value::String(command)), Some(Value::Number(seconds))) =
                    (object.get("command"), object.get("timeout"))
                {
                    found.push((command.clone(), seconds.as_u64().unwrap_or(0)));
                }
                object.values().for_each(|inner| collect(inner, found));
            }
            Value::Array(list) => list.iter().for_each(|inner| collect(inner, found)),
            _ => {}
        }
    }

    /// The platform and the moment that a command of a setting starts, when it starts `kioku hook`.
    fn moment_of(command: &str) -> Option<(String, String)> {
        let (_, after) = command.split_once(" /x/kioku hook ")?;
        let mut words = after.split_whitespace();
        Some((words.next()?.to_owned(), words.next()?.to_owned()))
    }

    // every platform of the table has a way to show its setting, and a platform that is not in the table has none.
    #[test]
    fn every_platform_of_the_table_has_a_builder() {
        for table in PLATFORMS {
            assert!(builder(table.name).is_some(), "{}", table.name);
        }
        assert!(builder("zzplatform").is_none());
    }

    // each moment of each table is in the setting of its platform exactly once, with the timeout of its row and a default
    // deadline lower than it, and no moment that is not in the table is there.
    #[test]
    fn each_moment_of_each_table_is_in_its_setting_once_with_its_timeout() {
        for table in PLATFORMS {
            let make = builder(table.name).expect("a builder");
            let shown = make(&setup()).expect("a setting");
            let mut found = Vec::new();
            for block in shown.blocks.iter().filter(|b| b.name != "plugin") {
                let value: Value = serde_json::from_str(&block.body).expect("JSON");
                collect(&value, &mut found);
            }
            let started: Vec<(String, String, u64)> = found
                .iter()
                .filter_map(|(command, seconds)| {
                    moment_of(command).map(|(platform, moment)| (platform, moment, *seconds))
                })
                .collect();
            for moment in table.moments {
                let rows: Vec<&(String, String, u64)> = started
                    .iter()
                    .filter(|(platform, name, _)| platform == table.name && name == moment.name)
                    .collect();
                if table.name == "opencode" {
                    assert!(rows.is_empty());
                    continue;
                }
                assert_eq!(rows.len(), 1, "{} {}", table.name, moment.name);
                let seconds = rows.first().map(|row| row.2).expect("a row");
                assert_eq!(
                    seconds, moment.hook_timeout,
                    "{} {}",
                    table.name, moment.name
                );
                assert!(
                    moment.default_deadline < seconds,
                    "{} {}",
                    table.name,
                    moment.name
                );
            }
            let expected = if table.name == "opencode" {
                0
            } else {
                table.moments.len()
            };
            assert_eq!(
                started.len(),
                expected,
                "{}: a moment outside the table",
                table.name
            );
        }
    }

    // the plugin waits as long as the timeout of the row of its moment, written once.
    #[test]
    fn the_plugin_waits_the_timeout_of_its_row() {
        let table = PLATFORMS
            .iter()
            .find(|table| table.name == "opencode")
            .expect("opencode");
        assert_eq!(table.moments.len(), 1);
        let moment = table.moments.first().expect("a moment");
        let shown = opencode::show(&setup()).expect("a setting");
        let plugin = shown
            .blocks
            .iter()
            .find(|b| b.name == "plugin")
            .expect("a plugin");
        let wait = moment.hook_timeout * 1000;
        assert!(plugin.body.contains(&format!("const WAIT_MS = {wait}\n")));
        assert_eq!(plugin.body.matches(&wait.to_string()).count(), 1);
        assert!(moment.default_deadline < moment.hook_timeout);
    }

    // a moment that is not in the table cannot be shown.
    #[test]
    fn a_moment_that_is_not_in_the_table_has_no_timeout() {
        assert!(timeout("claude-code", "zzmoment").is_err());
        assert!(timeout("zzplatform", "session-start").is_err());
        assert_eq!(timeout("claude-code", "session-end").expect("a row"), 5);
    }
}
