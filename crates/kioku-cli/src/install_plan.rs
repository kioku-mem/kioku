//! The entries that the installer would write in each platform. They are made of what `kioku admin hookup` shows for the
//! same agent, read again as values, so that the commands of the hooks and the blocks of the servers of the plan are the
//! ones of `hookup` and not a second copy of them.

use crate::admin_hookup::{Setup, Shown};
use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_file::{Body, Target, Want};
use crate::install_other::Watch;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The folders where the three platforms keep their settings.
pub(crate) struct Folders {
    pub(crate) claude: PathBuf,
    pub(crate) gemini: PathBuf,
    pub(crate) opencode: PathBuf,
}

/// What one platform needs: files, and the server for assistants, which Claude Code takes by a command.
pub(crate) struct Built {
    pub(crate) files: Vec<Target>,
    pub(crate) server: Option<Value>,
}

fn odd(what: &str) -> Failure {
    Failure::refused(format!(
        "the block {what} of hookup has a form that the installer does not know"
    ))
}

/// The value of a block of JSON of `hookup`.
fn block_json(shown: &Shown, name: &str) -> Result<Value, Failure> {
    let block = shown
        .blocks
        .iter()
        .find(|block| block.name == name)
        .ok_or_else(|| odd(name))?;
    serde_json::from_str(&block.body).map_err(|_| odd(name))
}

/// The server of the block `mcp`, found by the names of the objects that hold it, when the block is there.
fn server_of(shown: &Shown, path: &[&str]) -> Result<Option<Value>, Failure> {
    if !shown.blocks.iter().any(|block| block.name == "mcp") {
        return Ok(None);
    }
    let mut value = block_json(shown, "mcp")?;
    for name in path {
        value = value.get(*name).cloned().ok_or_else(|| odd("mcp"))?;
    }
    Ok(Some(value))
}

fn server_line(server: &Value) -> String {
    format!("  server {server}")
}

/// The lines that show the hooks of one event: the matcher, the timeout and the command of each one. An entry is a group
/// that has its own list of hooks, or a hook.
fn hook_lines(event: &str, entries: &[Value]) -> Vec<String> {
    let mut lines = Vec::new();
    for entry in entries {
        let matcher = entry.get("matcher").and_then(Value::as_str);
        let inside = entry.get("hooks").and_then(Value::as_array);
        let hooks: Vec<&Value> = inside.map_or_else(|| vec![entry], |list| list.iter().collect());
        for hook in hooks {
            let command = hook.get("command").cloned().unwrap_or_default();
            let seconds = hook
                .get("timeout")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            let matcher = matcher.map_or_default(|text| format!(" | matcher {}", plain(text)));
            lines.push(format!(
                "  hook {event}{matcher} | timeout {seconds} | command {command}"
            ));
        }
    }
    lines
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn target(path: PathBuf, body: Body, hooks: bool, shows: Vec<String>, watch: Watch) -> Target {
    Target {
        path,
        body,
        hooks,
        stop: None,
        shows,
        watch,
        adopt: false,
        known: Vec::new(),
    }
}

fn claude(shown: &Shown, setup: &Setup<'_>, dir: &Path) -> Result<Built, Failure> {
    let settings = block_json(shown, "settings")?;
    let events = settings
        .get("hooks")
        .and_then(Value::as_object)
        .ok_or_else(|| odd("settings"))?;
    let (mut wants, mut lines) = (Vec::new(), Vec::new());
    for (event, groups) in events {
        let items = groups.as_array().cloned().unwrap_or_default();
        lines.extend(hook_lines(event, &items));
        wants.push(Want::Items {
            place: vec!["hooks".to_owned(), event.clone()],
            items,
        });
    }
    if let Value::Object(env) = setup.environment() {
        wants.push(Want::Keys {
            place: strings(&["env"]),
            pairs: env.into_iter().collect(),
        });
    }
    let look = Watch::Hooks(strings(&["hooks"]));
    let file = target(
        dir.join("settings.json"),
        Body::Json(wants),
        true,
        lines,
        look,
    );
    Ok(Built {
        files: vec![file],
        server: server_of(shown, &["mcpServers", "kioku"])?,
    })
}

fn antigravity(shown: &Shown, dir: &Path) -> Result<Built, Failure> {
    let hooks = block_json(shown, "hooks")?
        .get("kioku")
        .cloned()
        .ok_or_else(|| odd("hooks"))?;
    let mut lines = Vec::new();
    for (event, entries) in hooks.as_object().ok_or_else(|| odd("hooks"))? {
        lines.extend(hook_lines(
            event,
            entries.as_array().map_or(&[][..], Vec::as_slice),
        ));
    }
    let wants = vec![Want::Keys {
        place: Vec::new(),
        pairs: vec![("kioku".to_owned(), hooks)],
    }];
    let mut files = vec![target(
        dir.join("hooks.json"),
        Body::Json(wants),
        true,
        lines,
        Watch::Hooks(Vec::new()),
    )];
    let server = server_of(shown, &["mcpServers", "kioku"])?;
    if let Some(server) = &server {
        let wants = vec![Want::Keys {
            place: strings(&["mcpServers"]),
            pairs: vec![("kioku".to_owned(), server.clone())],
        }];
        files.push(target(
            dir.join("mcp_config.json"),
            Body::Json(wants),
            false,
            vec![server_line(server)],
            Watch::Servers(strings(&["mcpServers"])),
        ));
    }
    Ok(Built {
        files,
        server: None,
    })
}

fn opencode(shown: &Shown, dir: &Path) -> Result<Built, Failure> {
    let plugin = shown
        .blocks
        .iter()
        .find(|block| block.name == "plugin")
        .ok_or_else(|| odd("plugin"))?;
    let place = dir.join("plugins").join("kioku").join("index.js");
    let mut files = vec![target(
        place,
        Body::Text(plugin.body.clone()),
        false,
        Vec::new(),
        Watch::Nothing,
    )];
    if let Some(server) = server_of(shown, &["mcp", "servers", "kioku"])? {
        let (json, jsonc) = (dir.join("opencode.json"), dir.join("opencode.jsonc"));
        let both = json.exists() && jsonc.exists();
        let path = if json.exists() { json } else { jsonc };
        let wants = vec![Want::Keys {
            place: strings(&["mcp", "servers"]),
            pairs: vec![("kioku".to_owned(), server.clone())],
        }];
        let look = Watch::Servers(strings(&["mcp", "servers"]));
        let lines = vec![server_line(&server)];
        let mut file = target(path, Body::Json(wants), false, lines, look);
        if both {
            file.stop = Some("and opencode.jsonc both exist; OpenCode merges them, and which one to edit is the owner's call".to_owned());
        }
        files.push(file);
    }
    Ok(Built {
        files,
        server: None,
    })
}

/// The entries of one platform, made from what `hookup` shows for it.
pub(crate) fn build(
    platform: &str,
    (shown, setup): (&Shown, &Setup<'_>),
    folders: &Folders,
) -> Result<Built, Failure> {
    match platform {
        "claude-code" => claude(shown, setup, &folders.claude),
        "antigravity" => antigravity(shown, &folders.gemini),
        _ => opencode(shown, &folders.opencode),
    }
}
