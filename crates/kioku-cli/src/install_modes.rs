//! The two modes of the installer. In `simple` one agent starts every platform; in `multi` each platform starts an agent of its
//! own, which is the name of the platform unless `--agent-for` says another. This file reads the words of the command line that
//! say the mode and the agents, holds what a run wants (the mode and the agent of each platform) and decides whether a run is a
//! change of mode over what the manifest says.

use crate::admin_hookup::unknown_platform;
use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_agents::platforms;
use crate::install_house::{DEFAULT_AGENT, House, named};
use crate::install_manifest::MULTI;
use crate::install_state::folder_of;
use crate::uninstall_manifest::{Loaded, open};
use std::path::Path;

/// The mode that a run asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// One agent for every platform.
    Simple,
    /// One agent for each platform.
    Multi,
}

impl Mode {
    /// The word of the command line and of the manifest.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Multi => MULTI,
        }
    }
}

/// Platforms with the agent that each one starts, as `--agent-for` gives them.
pub type Pairs = Vec<(String, String)>;

/// The words of the command line that say the mode and the agents, checked for their form: the mode, and the pairs
/// `<platform>=<name>` of `--agent-for`. `--agent` is the agent of the simple mode, and `--agent-for` the agents of the multi
/// mode, so each one goes only with its mode.
pub(crate) fn read(
    (mode, agent): (Option<&str>, Option<&str>),
    agent_for: &[String],
) -> Result<(Option<Mode>, Pairs), Failure> {
    let mode = match mode {
        None => None,
        Some("simple") => Some(Mode::Simple),
        Some(MULTI) => Some(Mode::Multi),
        Some(other) => {
            return Err(Failure::usage(format!(
                "--mode is simple or multi, not '{}'",
                plain(other)
            )));
        }
    };
    let mut pairs: Vec<(String, String)> = Vec::new();
    for text in agent_for {
        let form = || {
            Failure::usage(format!(
                "--agent-for takes <platform>=<name>, not '{}'",
                plain(text)
            ))
        };
        let (platform, name) = text.split_once('=').ok_or_else(form)?;
        if platform.is_empty() || name.is_empty() {
            return Err(form());
        }
        if pairs.iter().any(|(held, _)| held == platform) {
            return Err(Failure::usage(format!(
                "--agent-for names {} twice",
                plain(platform)
            )));
        }
        pairs.push((platform.to_owned(), name.to_owned()));
    }
    if mode != Some(Mode::Multi) && !pairs.is_empty() {
        return Err(Failure::usage(
            "--agent-for goes with --mode multi: in the simple mode --agent names the one agent",
        ));
    }
    if mode == Some(Mode::Multi) && agent.is_some() {
        return Err(Failure::usage(
            "--agent goes with the simple mode: in --mode multi, --agent-for <platform>=<name> names the agent of a platform",
        ));
    }
    Ok((mode, pairs))
}

/// What a run wants: the mode and the agent of each platform that it takes.
pub(crate) struct Wanted {
    pub(crate) mode: Mode,
    agents: Vec<(String, String)>,
}

impl Wanted {
    /// The agents of `names`, the platforms of the run: the one agent of the simple mode, or in the multi mode the one that
    /// `pairs` give and, for a platform with none, the name of the platform. A pair that names a platform that is not in
    /// `names` is a refusal.
    pub(crate) fn new(
        mode: Mode,
        (agent, pairs): (Option<&str>, &[(String, String)]),
        names: &[&str],
    ) -> Result<Self, Failure> {
        for (platform, _) in pairs {
            if !platforms().iter().any(|known| known.name == platform) {
                return Err(unknown_platform(platform));
            }
            if !names.contains(&platform.as_str()) {
                return Err(Failure::refused(format!(
                    "--agent-for names {}, which this run does not take\nhint: the platforms of this run are {}",
                    plain(platform),
                    names.join(", ")
                )));
            }
        }
        let agents = names
            .iter()
            .map(|name| {
                let own = pairs.iter().find(|(platform, _)| platform == name);
                let agent = match (mode, own) {
                    (Mode::Multi, Some((_, given))) => given.clone(),
                    (Mode::Multi, None) => (*name).to_owned(),
                    (Mode::Simple, _) => agent.unwrap_or(DEFAULT_AGENT).to_owned(),
                };
                ((*name).to_owned(), agent)
            })
            .collect();
        Ok(Self { mode, agents })
    }

    /// The agent that a platform starts.
    pub(crate) fn of(&self, platform: &str) -> Option<&str> {
        self.agents
            .iter()
            .find(|(name, _)| name == platform)
            .map(|(_, agent)| agent.as_str())
    }

    /// Each platform with its agent.
    pub(crate) fn pairs(&self) -> Vec<(&str, &str)> {
        self.agents
            .iter()
            .map(|(platform, agent)| (platform.as_str(), agent.as_str()))
            .collect()
    }

    /// The first line of what an install says: the mode and, in the simple one, its agent.
    pub(crate) fn head(&self, platforms: usize) -> String {
        match (self.mode, self.names().first()) {
            (Mode::Simple, Some(agent)) => {
                format!("install | mode simple | agent {agent} | {platforms} platforms\n")
            }
            _ => format!(
                "install | mode {} | {platforms} platforms\n",
                self.mode.as_str()
            ),
        }
    }

    /// The agents, each once, in the order of the platforms.
    pub(crate) fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for (_, agent) in &self.agents {
            if !names.contains(&agent.as_str()) {
                names.push(agent);
            }
        }
        names
    }

    /// Whether the manifest says another mode, or another agent for some platform that it has.
    pub(crate) fn changes(&self, loaded: &Loaded) -> bool {
        loaded.mode() != self.mode.as_str()
            || self
                .agents
                .iter()
                .any(|(platform, agent)| loaded.agent_of(platform) != Some(agent.as_str()))
    }
}

/// The agents of a run, each with whether the house knows it already: none can be the owner.
pub(crate) fn find_agents(wanted: &Wanted, house: &House) -> Result<Vec<(String, bool)>, Failure> {
    let option = match wanted.mode {
        Mode::Simple => "--agent",
        Mode::Multi => "--agent-for <platform>=<name>",
    };
    wanted
        .names()
        .into_iter()
        .map(|name| named(name, house, option))
        .collect()
}

/// What a change of mode adds to what a sync says.
pub(crate) struct Change {
    pub(crate) wanted: Wanted,
    /// The mode that the manifest had.
    pub(crate) from: String,
    /// The agents of the run, and whether the house has each one.
    pub(crate) agents: Vec<(String, bool)>,
    /// The agents that stop being used and still hold tasks.
    pub(crate) notes: Vec<String>,
}

/// The manifest, read for a run of `install`. With `--mode` it is read whole, as `uninstall` reads it, because the run may
/// rewrite it. Without `--mode` the run is the install of before, which does not read it in the preview, so a manifest that
/// cannot be read is left to the steps that read it, and a manifest of the multi mode is a refusal: the install of the simple
/// mode would write beside it an entry for the agent `assistant`.
pub(crate) fn before(user: &Path, mode: Option<Mode>) -> Result<Option<Loaded>, Failure> {
    let dir = folder_of(user);
    if mode.is_some() {
        return open(&dir);
    }
    match open(&dir) {
        Ok(Some(loaded)) if loaded.mode() == MULTI => Err(Failure::refused(
            "the installer is in the multi mode, and this command would write the simple one beside it\nhint: run it with --mode multi to keep the multi mode, or with --mode simple to go back",
        )),
        _ => Ok(None),
    }
}
