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

    #[test]
    fn the_options_of_a_tool_are_read_from_the_words_its_fields_make() {
        let options = |name: &str| -> Vec<String> {
            find(name).map_or_else(Vec::new, |(_, spec)| spec.options().into_iter().collect())
        };
        assert_eq!(options("memory_search"), ["--drawer", "--limit", "--task"]);
        assert_eq!(
            options("memory_thing"),
            ["--all", "--all-cables", "--drawer"]
        );
        assert_eq!(
            options("memory_close_task"),
            [
                "--abandoned",
                "--close-children",
                "--done",
                "--proof",
                "--reason"
            ]
        );
        assert_eq!(options("memory_take_task"), Vec::<String>::new());
        assert_eq!(options("memory_session"), ["--from"]);
    }
}
