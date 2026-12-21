//! The list of tools of the server, built from the table of names of the terminal library, and the tool of a name.

use crate::fields;
use crate::spec::Spec;
use crate::{tools_read, tools_session, tools_task, tools_write};
use kioku_cli::tool_names::{TOOLS, ToolName};
use rmcp::model::{JsonObject, MetaObject, Tool, ToolAnnotations};
use serde_json::Value;
use std::sync::Arc;

/// Every tool the server knows, each found in the table of names by its command.
const SPECS: [&Spec; 15] = [
    &tools_read::BRIEF,
    &tools_read::SEARCH,
    &tools_read::SHOW,
    &tools_read::THING,
    &tools_write::SAVE,
    &tools_write::SUPERSEDE,
    &tools_write::JOT,
    &tools_task::OPEN,
    &tools_task::TAKE,
    &tools_task::NOTE,
    &tools_task::PARK,
    &tools_task::CLOSE,
    &tools_session::SESSION_TOOL,
    &tools_session::CLOSE_SESSION,
    &tools_session::COMMAND,
];

/// The key of `_meta` that asks a client to load a tool without being asked.
const ALWAYS_LOAD: &str = "anthropic/alwaysLoad";

fn spec_of(entry: &ToolName) -> Option<&'static Spec> {
    SPECS
        .iter()
        .find(|spec| spec.command == entry.command)
        .copied()
}

/// The tool of this name, with its name as the table writes it; `None` when the table has no tool of that name.
#[must_use]
pub fn find(name: &str) -> Option<(&'static str, &'static Spec)> {
    let entry = TOOLS.iter().find(|entry| entry.name == name)?;
    spec_of(entry).map(|spec| (entry.name, spec))
}

/// One tool as the list says it: name, title, description, schema, the four hints and, for the tools a client loads
/// without being asked, the key that says so.
fn tool(name: &'static str, spec: &Spec) -> Tool {
    let hints = ToolAnnotations::new()
        .read_only(spec.reads)
        .destructive(false)
        .idempotent(spec.reads)
        .open_world(false);
    let tool = Tool::new(
        name,
        spec.description,
        Arc::new(fields::schema(spec.fields)),
    )
    .with_title(spec.title)
    .with_annotations(hints);
    if spec.always {
        let mut meta = JsonObject::new();
        meta.insert(ALWAYS_LOAD.to_owned(), Value::Bool(true));
        tool.with_meta(MetaObject(meta))
    } else {
        tool
    }
}

/// Every tool, in the order of the table of names.
#[must_use]
pub fn tools() -> Vec<Tool> {
    TOOLS
        .iter()
        .filter_map(|entry| spec_of(entry).map(|spec| tool(entry.name, spec)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_of_the_table_has_its_tool_and_no_tool_is_left_over() {
        assert_eq!(tools().len(), TOOLS.len());
        for spec in SPECS {
            assert!(TOOLS.iter().any(|entry| entry.command == spec.command));
        }
        assert!(find("memory_close_session").is_some());
        assert!(find("search").is_none());
        assert!(find("kioku").is_none());
    }

    /// The commands of every day: a client loads their tools without being asked.
    const DAILY: [&str; 12] = [
        "brief",
        "search",
        "show",
        "thing",
        "save",
        "supersede",
        "open",
        "take",
        "note",
        "close",
        "session",
        "",
    ];

    // the tools of every day, and no other, carry the key that asks a client to load them; the rest carry no `_meta`.
    #[test]
    fn the_tools_of_every_day_and_no_other_ask_to_be_loaded() {
        let listed = tools();
        for (entry, tool) in TOOLS.iter().zip(&listed) {
            let meta = tool.meta.as_ref().map(|meta| Value::Object(meta.0.clone()));
            let expected = DAILY
                .contains(&entry.command)
                .then(|| serde_json::json!({ "anthropic/alwaysLoad": true }));
            assert_eq!(meta, expected, "{}", entry.name);
        }
        let asked = listed.iter().filter(|tool| tool.meta.is_some()).count();
        assert_eq!(asked, DAILY.len());
    }
}
