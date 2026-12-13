//! The names of the tools of the server for assistants and the command each one runs. The server lists its tools from
//! this table and the hooks read a call to one of them as its command: the names live here and nowhere else.

/// One tool of the server: its name and the words of the command it runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ToolName {
    /// The name of the tool, as the client shows it to the model.
    pub name: &'static str,
    /// The words of the command it runs, without the word `kioku`; empty for the generic tool.
    pub command: &'static str,
}

const fn tool(name: &'static str, command: &'static str) -> ToolName {
    ToolName { name, command }
}

/// The tools of the server, in the order of the list it announces. The generic one is last.
pub const TOOLS: [ToolName; 15] = [
    tool("memory_brief", "brief"),
    tool("memory_search", "search"),
    tool("memory_show", "show"),
    tool("memory_thing", "thing"),
    tool("memory_save", "save"),
    tool("memory_supersede", "supersede"),
    tool("memory_jot", "jot"),
    tool("memory_open_task", "open"),
    tool("memory_take_task", "take"),
    tool("memory_note_task", "note"),
    tool("memory_park_task", "park"),
    tool("memory_close_task", "close"),
    tool("memory_session", "session"),
    tool("memory_close_session", "session close"),
    tool(GENERIC, ""),
];

/// The generic tool: it runs any command but `hook`, given as a list of its words or as one line. The tools with a name
/// are the way for what they say; this one runs the rest and any line that a hint printed.
pub const GENERIC: &str = "memory_command";

/// The name of a tool for one command, as the table gives it.
#[must_use]
pub fn name_of(command: &str) -> &'static str {
    TOOLS
        .iter()
        .find(|tool| tool.command == command)
        .map_or(GENERIC, |tool| tool.name)
}

/// The command of a named tool; `None` for the generic tool and for a name that is not in the table.
#[must_use]
pub fn command_of(name: &str) -> Option<&'static str> {
    TOOLS
        .iter()
        .find(|tool| tool.name == name && !tool.command.is_empty())
        .map(|tool| tool.command)
}

/// The tool that runs the command these words start, when it has a tool of its own: `session close` has its own, and
/// the other words of `session` are `memory_session`. A first `--` is skipped, as the terminal skips it.
#[must_use]
pub fn tool_of_words(words: &[String]) -> Option<&'static str> {
    let mut words = words.iter().map(String::as_str).peekable();
    if words.peek() == Some(&"--") {
        words.next();
    }
    let first = words.next()?;
    let command = match (first, words.next()) {
        ("session", Some("close")) => "session close",
        _ => first,
    };
    TOOLS
        .iter()
        .find(|tool| tool.command == command && !tool.command.is_empty())
        .map(|tool| tool.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn every_name_is_of_the_family_and_ends_with_the_word_of_its_command() {
        for tool in TOOLS {
            assert!(tool.name.starts_with("memory_"), "{tool:?}");
            let word = tool.command.split(' ').next().unwrap_or_default();
            assert!(tool.name.contains(word), "{tool:?}");
        }
        assert_eq!(name_of("open"), "memory_open_task");
        assert_eq!(name_of("wire"), GENERIC);
    }

    #[test]
    fn the_words_of_a_command_find_its_tool_and_the_rest_find_none() {
        assert_eq!(
            tool_of_words(&words(&["search", "x"])),
            Some("memory_search")
        );
        assert_eq!(tool_of_words(&words(&["--", "save"])), Some("memory_save"));
        assert_eq!(
            tool_of_words(&words(&["session", "close"])),
            Some("memory_close_session")
        );
        assert_eq!(
            tool_of_words(&words(&["session", "show"])),
            Some("memory_session")
        );
        assert_eq!(tool_of_words(&words(&["session"])), Some("memory_session"));
        assert_eq!(tool_of_words(&words(&["list", "search"])), None);
        assert_eq!(tool_of_words(&words(&["--", "--", "save"])), None);
        assert_eq!(tool_of_words(&[]), None);
        assert_eq!(command_of("memory_close_session"), Some("session close"));
        assert_eq!(command_of(GENERIC), None);
        assert_eq!(command_of("search"), None);
    }
}
