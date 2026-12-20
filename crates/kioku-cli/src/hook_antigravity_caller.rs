//! The terminal of Antigravity has no variable that says who calls, and Kioku refuses every order that does not know it. The
//! hook of `pre-tool-use` already knows them, from its own command line or its environment, so it puts them in front of
//! the line of commands. The line is run by the shell after them, so an assignment or an `export`
//! of the line wins, and a variable that the shell already has is not changed.

use crate::session::{AGENT_VAR, HOME_VAR, declared_agent, given_home};
use crate::terminal_reader::{call_of, every, parse};
use serde_json::{Value, json};
use std::path::Path;

/// The most letters of the name of an agent.
const MOST_LETTERS: usize = 64;
/// The field of the arguments of the tool that holds the line of commands.
const LINE_FIELD: &str = "CommandLine";

/// Who calls and where the house is, as the hook that runs knows them.
pub(crate) struct Caller {
    agent: String,
    home: Option<String>,
}

impl Caller {
    /// The caller of the hook that runs: the agent of its command line or its environment when the name is a good one,
    /// and the house given the same way when it is an absolute path with no control character. Without a good agent,
    /// nobody.
    pub(crate) fn from_environment() -> Option<Self> {
        Self::of(
            declared_agent().ok().flatten(),
            given_home().and_then(|home| home.into_string().ok()),
        )
    }

    fn of(agent: Option<String>, home: Option<String>) -> Option<Self> {
        let agent = agent.filter(|name| is_agent(name))?;
        let home = home
            .filter(|path| Path::new(path).is_absolute() && !path.chars().any(char::is_control));
        Some(Self { agent, home })
    }

    /// The lines of shell that give the variables that the shell does not have yet.
    fn lines(&self) -> String {
        let mut text = give(AGENT_VAR, &self.agent);
        if let Some(home) = &self.home {
            text.push_str(&give(HOME_VAR, home));
        }
        text
    }
}

/// Whether the text is the name of an agent: lower-case letters, digits, `-` and `_`.
fn is_agent(name: &str) -> bool {
    (1..=MOST_LETTERS).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// A line that sets `name` to `value` when the shell has no value for it: POSIX on Unix, PowerShell on Windows.
pub(crate) fn give(name: &str, value: &str) -> String {
    give_for(name, value, cfg!(windows))
}

fn give_for(name: &str, value: &str, windows: bool) -> String {
    if windows {
        let quoted = value.replace('\'', "''");
        format!("if (-not $env:{name}) {{ $env:{name} = '{quoted}' }}\n")
    } else {
        let quoted = value.replace('\'', "'\\''");
        format!("[ -n \"${{{name}:-}}\" ] || export {name}='{quoted}'\n")
    }
}

/// Whether a line of commands holds an order of Kioku, also inside `$( )`, backticks and `bash -c`.
fn holds_an_order(text: &str) -> bool {
    parse(text, 0)
        .ok()
        .and_then(|first_level| every(&first_level).ok())
        .is_some_and(|all| all.iter().any(|command| call_of(command).is_some()))
}

/// The answer once the caller is told: an answer that approves a line that holds an order of Kioku, as it is or rewritten,
/// gets the lines of the caller in front of the line that it says to run. Any other answer is as it was, and so is every
/// answer when nobody is calling.
pub(crate) fn told(answer: Value, text: &str, caller: Option<&Caller>) -> Value {
    let Some(caller) = caller else {
        return answer;
    };
    if answer.get("decision") != Some(&json!("allow")) || !holds_an_order(text) {
        return answer;
    }
    let line = answer
        .pointer("/overwrite/CommandLine")
        .and_then(Value::as_str)
        .unwrap_or(text);
    json!({
        "decision": "allow",
        "overwrite": { LINE_FIELD: format!("{}{line}", caller.lines()) },
    })
}

#[cfg(test)]
mod tests {
    use super::give_for;

    #[test]
    fn caller_lines_use_posix_on_unix_and_powershell_on_windows() {
        assert_eq!(
            give_for("KIOKU_AGENT", "bo", false),
            "[ -n \"${KIOKU_AGENT:-}\" ] || export KIOKU_AGENT='bo'\n"
        );
        assert_eq!(
            give_for("KIOKU_HOME", "/it's/house", false),
            "[ -n \"${KIOKU_HOME:-}\" ] || export KIOKU_HOME='/it'\\''s/house'\n"
        );
        assert_eq!(
            give_for("KIOKU_AGENT", "bo", true),
            "if (-not $env:KIOKU_AGENT) { $env:KIOKU_AGENT = 'bo' }\n"
        );
        assert_eq!(
            give_for("KIOKU_HOME", "C:/it's/house", true),
            "if (-not $env:KIOKU_HOME) { $env:KIOKU_HOME = 'C:/it''s/house' }\n"
        );
        assert_eq!(
            give_for("KIOKU_SESSION", "chat-1_b", false),
            "[ -n \"${KIOKU_SESSION:-}\" ] || export KIOKU_SESSION='chat-1_b'\n"
        );
        assert_eq!(
            give_for("KIOKU_SESSION", "chat-1_b", true),
            "if (-not $env:KIOKU_SESSION) { $env:KIOKU_SESSION = 'chat-1_b' }\n"
        );
    }
}
