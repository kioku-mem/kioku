//! The requirements of a package: what the package needs on the machine before it is installed, as its list says it under
//! `requires`. Each one has a name, a command that ends well when it is there, and, for each system, the command that puts it.
//! The program does not know what a requirement is: it runs the commands of the list, each one a list of words, with no shell.

use crate::install_package::agent;
use serde_json::Value;

/// The systems that a list may name for the command that puts a requirement.
const SYSTEMS: [&str; 3] = ["linux", "macos", "windows"];
/// The mark that a command has where the folder of the settings of the agent of the requirement goes.
pub(crate) const AGENT_MARK: &str = "{{agent_dir}}";

/// One requirement of a package, checked.
pub(crate) struct Requirement {
    pub(crate) name: String,
    /// The command that ends well when the requirement is there.
    pub(crate) check: Vec<String>,
    /// The command that puts it, for each system that the list names.
    pub(crate) install: Vec<(String, Vec<String>)>,
    /// The agents that it is for; none is any agent.
    agents: Vec<String>,
    /// The agent whose program it puts.
    pub(crate) provides: Option<String>,
}

impl Requirement {
    /// The agents that it is for: the one whose program it puts, or the ones that the list names.
    fn meant(&self) -> Vec<&str> {
        match &self.provides {
            Some(name) => vec![name.as_str()],
            None => self.agents.iter().map(String::as_str).collect(),
        }
    }

    /// Whether a run that takes the agents `chosen` looks at it.
    pub(crate) fn taken(&self, chosen: &[&str]) -> bool {
        let meant = self.meant();
        meant.is_empty() || meant.iter().any(|name| chosen.contains(name))
    }

    /// The agent that it is for, when it is for one.
    pub(crate) fn one_agent(&self) -> Option<&str> {
        match self.meant().as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// The command that puts it on `system`, when the list has one.
    pub(crate) fn command_for(&self, system: &str) -> Option<&[String]> {
        (self.install.iter())
            .find(|(name, _)| name == system)
            .map(|(_, words)| words.as_slice())
    }
}

/// A list of texts of the list.
pub(crate) fn texts(raw: Option<&Value>, field: &str, at: &str) -> Result<Vec<String>, String> {
    let words: Option<Vec<String>> = raw.and_then(Value::as_array).and_then(|all| {
        all.iter()
            .map(|word| word.as_str().map(str::to_owned))
            .collect()
    });
    words.ok_or_else(|| format!("{at} has no list of texts `{field}`"))
}

/// A command of the list: a list of texts that is not empty.
pub(crate) fn command(raw: Option<&Value>, field: &str, at: &str) -> Result<Vec<String>, String> {
    let words = texts(raw, field, at)?;
    if words.is_empty() {
        return Err(format!("{at} has an empty command `{field}`"));
    }
    Ok(words)
}

fn one(raw: &Value, at: &str) -> Result<Requirement, String> {
    let name = (raw.get("name").and_then(Value::as_str))
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("{at} has no text `name`"))?;
    let check = command(raw.get("check"), "check", at)?;
    let systems = (raw.get("install").and_then(Value::as_object))
        .ok_or_else(|| format!("{at} has no object `install`"))?;
    let mut install = Vec::new();
    for (system, words) in systems {
        if !SYSTEMS.contains(&system.as_str()) {
            return Err(format!(
                "{at} names the system {system}, which is not one of linux, macos, windows"
            ));
        }
        let words = command(Some(words), &format!("install.{system}"), at)?;
        install.push((system.clone(), words));
    }
    let agents = match raw.get("agents") {
        None => Vec::new(),
        some => texts(some, "agents", at)?,
    };
    let provides = match raw.get("provides") {
        None => None,
        Some(Value::String(name)) => Some(name.clone()),
        Some(_) => return Err(format!("{at} has no text `provides`")),
    };
    if provides.is_some() && raw.get("agents").is_some() {
        return Err(format!("{at} has both `agents` and `provides`"));
    }
    for name in agents.iter().chain(provides.iter()) {
        agent(name)?;
    }
    let requirement = Requirement {
        name: name.to_owned(),
        check,
        install,
        agents,
        provides,
    };
    let mut words = (requirement.install.iter())
        .flat_map(|(_, words)| words)
        .chain(&requirement.check);
    if requirement.one_agent().is_none() && words.any(|word| word.contains(AGENT_MARK)) {
        return Err(format!("{at} has {AGENT_MARK} and is not for one agent"));
    }
    Ok(requirement)
}

/// The requirements of the list, which may have none.
///
/// # Errors
/// Returns what is wrong with them: `requires` that is not a list, a requirement without a name or without its check, an empty
/// command, an unknown system or agent, two requirements with one name.
pub(crate) fn read(list: &Value) -> Result<Vec<Requirement>, String> {
    let all = match list.get("requires") {
        None => return Ok(Vec::new()),
        Some(Value::Array(all)) => all,
        Some(_) => return Err("`requires` is not a list".to_owned()),
    };
    let mut found: Vec<Requirement> = Vec::new();
    for (number, raw) in all.iter().enumerate() {
        let requirement = one(raw, &format!("requires {}", number.saturating_add(1)))?;
        if found.iter().any(|before| before.name == requirement.name) {
            return Err(format!("two requirements are named {}", requirement.name));
        }
        found.push(requirement);
    }
    Ok(found)
}
