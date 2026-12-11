//! The checks of a package: what the package runs after it is installed to see that what it put works, as the list says it
//! under `checks`. Each one has a name, a command (a list of words, with the marks of a requirement), a text for its input,
//! and what has to happen: the status it ends with and, if asked, a text that its output has and a text that it has not. The
//! program does not know what a check tries: it runs the command and compares.

use crate::install_package::agent;
use crate::install_requires::{AGENT_MARK, command, texts};
use serde_json::Value;

/// One check of a package, checked.
pub(crate) struct Check {
    pub(crate) name: String,
    /// The agents that it is for; none is any agent.
    agents: Vec<String>,
    pub(crate) command: Vec<String>,
    /// What the command gets on its input.
    pub(crate) input: String,
    /// The status that the command has to end with.
    pub(crate) status: i64,
    /// A text that the output of the command has to have.
    pub(crate) contains: Option<String>,
    /// A text that the output of the command cannot have.
    pub(crate) lacks: Option<String>,
}

impl Check {
    /// Whether a run that takes the agents `chosen` runs it.
    pub(crate) fn taken(&self, chosen: &[&str]) -> bool {
        self.agents.is_empty()
            || self
                .agents
                .iter()
                .any(|name| chosen.contains(&name.as_str()))
    }

    /// The agent that it is for, when it is for one.
    pub(crate) fn one_agent(&self) -> Option<&str> {
        match self.agents.as_slice() {
            [one] => Some(one.as_str()),
            _ => None,
        }
    }
}

/// A text of the list that may be missing.
fn optional(raw: &Value, field: &str, at: &str) -> Result<Option<String>, String> {
    match raw.get(field) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(format!("{at} has a `{field}` that is not a text")),
    }
}

fn one(raw: &Value, at: &str) -> Result<Check, String> {
    let name = (raw.get("name").and_then(Value::as_str))
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("{at} has no text `name`"))?;
    let words = command(raw.get("command"), "command", at)?;
    let agents = match raw.get("agents") {
        None => Vec::new(),
        some => texts(some, "agents", at)?,
    };
    for one in &agents {
        agent(one)?;
    }
    let status = (raw.get("status").and_then(Value::as_i64))
        .ok_or_else(|| format!("{at} has no number `status`"))?;
    let check = Check {
        name: name.to_owned(),
        agents,
        command: words,
        input: optional(raw, "input", at)?.unwrap_or_default(),
        status,
        contains: optional(raw, "contains", at)?,
        lacks: optional(raw, "lacks", at)?,
    };
    if check.one_agent().is_none() && check.command.iter().any(|word| word.contains(AGENT_MARK)) {
        return Err(format!("{at} has {AGENT_MARK} and is not for one agent"));
    }
    Ok(check)
}

/// The checks of the list, which may have none.
///
/// # Errors
/// Returns what is wrong with them: `checks` that is not a list, a check without a name, a command or a status, an unknown
/// agent, `{{agent_dir}}` in a check that is not for one agent.
pub(crate) fn read(list: &Value) -> Result<Vec<Check>, String> {
    let all = match list.get("checks") {
        None => return Ok(Vec::new()),
        Some(Value::Array(all)) => all,
        Some(_) => return Err("`checks` is not a list".to_owned()),
    };
    let mut found = Vec::new();
    for (number, raw) in all.iter().enumerate() {
        found.push(one(raw, &format!("checks {}", number.saturating_add(1)))?);
    }
    Ok(found)
}
