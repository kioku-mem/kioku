//! The memory that a tool has of its own, which the installer turns off so that the agent keeps what it learns in Kioku, and
//! which uninstall gives back. Each switch is a key that is true when the memory is on: Claude Code has its memory on when
//! the key is not there, the others only when it is true. Claude Desktop, VS Code, Devin and Kiro have no key for it that
//! their documentation gives, and the installer leaves them as they are.

use crate::install_file::{Body, Target, Want};
use crate::install_other::Watch;
use crate::install_plan::target;
use crate::install_toml::Switch;
use std::path::Path;

/// The switch of the memory of a tool in its file of JSON: `autoMemoryEnabled` of the settings of Claude Code and
/// `experimental.autoMemory` of the settings of Gemini CLI.
pub(crate) fn json_off(platform: &str) -> Option<Want> {
    let (place, name, absent_on): (&[&str], &str, bool) = match platform {
        "claude-code" => (&[], "autoMemoryEnabled", true),
        "gemini-cli" => (&["experimental"], "autoMemory", false),
        _ => return None,
    };
    Some(Want::Off {
        place: place.iter().map(|name| (*name).to_owned()).collect(),
        name: name.to_owned(),
        absent_on,
    })
}

/// The switch of the memory of a tool in a file of TOML: `memories` of `[features]` of Codex and `enabled` of `[memory]` of
/// the terminal of Cursor.
pub(crate) fn toml_off(platform: &str) -> Option<Switch> {
    match platform {
        "codex" => Some(("features", "memories")),
        "cursor" => Some(("memory", "enabled")),
        _ => None,
    }
}

/// The file of the terminal of Cursor, under the home folder `user`, when it is there: the installer writes nothing else in
/// it and does not make it.
pub(crate) fn terminal(platform: &str, user: &Path) -> Option<Target> {
    let off = toml_off(platform).filter(|_| platform == "cursor")?;
    let path = user.join(".grok").join("config.toml");
    path.is_file().then(|| {
        let body = Body::Toml {
            block: None,
            off: Some(off),
        };
        target(path, body, false, Vec::new(), Watch::Nothing)
    })
}
