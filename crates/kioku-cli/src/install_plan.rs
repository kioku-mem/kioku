//! The entries that the installer would write in each platform. They are made of what `kioku admin hookup` shows for the
//! same agent, read again as values, so that the commands of the hooks and the blocks of the servers of the plan are the
//! ones of `hookup` and not a second copy of them.

use crate::admin_hookup::{Setup, Shown, unknown_platform};
use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_agents::{Form, installable};
use crate::install_file::{Body, Target, Want};
pub(crate) use crate::install_folders::Folders;
use crate::install_memory;
use crate::install_other::Watch;
use crate::install_paper;
use crate::install_server::of_block;
use crate::install_tools;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What one platform needs: files, and the server for assistants, which Claude Code takes by a command.
pub(crate) struct Built {
    pub(crate) files: Vec<Target>,
    pub(crate) server: Option<Value>,
}

pub(crate) fn odd(what: &str) -> Failure {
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
pub(crate) fn server_of(shown: &Shown, path: &[&str]) -> Result<Option<Value>, Failure> {
    if !shown.blocks.iter().any(|block| block.name == "mcp") {
        return Ok(None);
    }
    let mut value = block_json(shown, "mcp")?;
    for name in path {
        value = value.get(*name).cloned().ok_or_else(|| odd("mcp"))?;
    }
    Ok(Some(value))
}

pub(crate) fn server_line(server: &Value) -> String {
    format!("  server {server}")
}

/// The lines that show the hooks of one event: the matcher, the timeout and the command of each one, with its words when
/// the hook is a program and its words. An entry is a group that has its own list of hooks, or a hook.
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
            let words = hook
                .get("args")
                .map_or_default(|args| format!(" | args {args}"));
            lines.push(format!(
                "  hook {event}{matcher} | timeout {seconds} | command {command}{words}"
            ));
        }
    }
    lines
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

pub(crate) fn target(
    path: PathBuf,
    body: Body,
    hooks: bool,
    shows: Vec<String>,
    watch: Watch,
) -> Target {
    Target {
        path,
        body,
        hooks,
        stop: None,
        shows,
        watch,
        adopt: false,
        known: Vec::new(),
        refill: false,
        theirs: None,
    }
}

pub(crate) fn claude(
    shown: &Shown,
    setup: &Setup<'_>,
    folders: &Folders,
) -> Result<Built, Failure> {
    let dir = &folders.claude;
    let settings = block_json(shown, "settings")?;
    let events = settings
        .get("hooks")
        .and_then(Value::as_object)
        .ok_or_else(|| odd("settings"))?;
    let (mut wants, mut lines) = (Vec::new(), Vec::new());
    for (event, groups) in events.iter().filter(|_| setup.hooks) {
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
    wants.extend(install_memory::json_off("claude-code"));
    let look = Watch::Hooks(strings(&["hooks"]));
    let file = target(
        dir.join("settings.json"),
        Body::Json(wants),
        true,
        lines,
        look,
    );
    Ok(Built {
        files: vec![
            file,
            paper(
                &dir.join("rules"),
                install_paper::text(setup.agent, setup.exe, setup.mcp.is_some()),
            ),
        ],
        server: server_of(shown, &["mcpServers", "kioku"])?.map(of_block),
    })
}

/// The short paper at `kioku.md` in `folder`.
fn paper(folder: &Path, text: String) -> Target {
    let path = folder.join("kioku.md");
    target(path, Body::text(text), false, Vec::new(), Watch::Nothing)
}

pub(crate) fn antigravity(
    shown: &Shown,
    setup: &Setup<'_>,
    folders: &Folders,
) -> Result<Built, Failure> {
    let dir = &folders.gemini;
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
    let hooks_file = target(
        dir.join("hooks.json"),
        Body::Json(wants),
        true,
        lines,
        Watch::Hooks(Vec::new()),
    );
    let mut files: Vec<Target> = setup.hooks.then_some(hooks_file).into_iter().collect();
    files.extend(servers_file(shown, dir.join("mcp_config.json"))?);
    let rule = install_paper::always_on(setup.agent, setup.exe, setup.mcp.is_some());
    files.push(paper(&dir.join("rules"), rule));
    Ok(Built {
        files,
        server: None,
    })
}

pub(crate) fn opencode(
    shown: &Shown,
    setup: &Setup<'_>,
    folders: &Folders,
) -> Result<Built, Failure> {
    let dir = &folders.opencode;
    let plugin = shown
        .blocks
        .iter()
        .find(|block| block.name == "plugin")
        .ok_or_else(|| odd("plugin"))?;
    let place = dir.join("plugins").join("kioku").join("index.js");
    let script = target(
        place,
        Body::text(plugin.body.clone()),
        false,
        Vec::new(),
        Watch::Nothing,
    );
    let mut files: Vec<Target> = setup.hooks.then_some(script).into_iter().collect();
    let rules = dir.join("kioku-rules.md");
    let (mut wants, mut lines) = (Vec::new(), Vec::new());
    if let Some(server) = server_of(shown, &["mcp", "servers", "kioku"])? {
        lines.push(server_line(&server));
        wants.push(Want::Keys {
            place: strings(&["mcp", "servers"]),
            pairs: vec![("kioku".to_owned(), server)],
        });
    }
    wants.push(Want::Items {
        place: strings(&["instructions"]),
        items: vec![Value::String(rules.to_string_lossy().into_owned())],
    });
    let (json, jsonc) = (dir.join("opencode.json"), dir.join("opencode.jsonc"));
    let both = json.exists() && jsonc.exists();
    let path = if jsonc.exists() && !json.exists() {
        jsonc
    } else {
        json
    };
    let look = Watch::Servers(strings(&["mcp", "servers"]));
    let mut file = target(path, Body::Json(wants), false, lines, look);
    if both {
        file.stop = Some("and opencode.jsonc both exist; OpenCode merges them, and which one to edit is the owner's call".to_owned());
    }
    let text = install_paper::text(setup.agent, setup.exe, setup.mcp.is_some());
    files.push(target(
        rules,
        Body::text(text),
        false,
        Vec::new(),
        Watch::Nothing,
    ));
    files.push(file);
    Ok(Built {
        files,
        server: None,
    })
}

/// The server of the block `mcp` in `mcpServers` of the file of JSON at `path`, when the block is there.
pub(crate) fn servers_file(shown: &Shown, path: PathBuf) -> Result<Option<Target>, Failure> {
    let Some(server) = server_of(shown, &["mcpServers", "kioku"])? else {
        return Ok(None);
    };
    let line = server_line(&server);
    let wants = vec![Want::Keys {
        place: strings(&["mcpServers"]),
        pairs: vec![("kioku".to_owned(), server)],
    }];
    let look = Watch::Servers(strings(&["mcpServers"]));
    Ok(Some(target(
        path,
        Body::Json(wants),
        false,
        vec![line],
        look,
    )))
}

/// The entries of one platform, made from what `hookup` shows for it in the form of its row.
pub(crate) fn build(
    name: &str,
    (shown, setup): (&Shown, &Setup<'_>),
    folders: &Folders,
) -> Result<Built, Failure> {
    let row = installable(name).ok_or_else(|| unknown_platform(name))?;
    match row.form {
        Some(Form::Hookup(plan)) => plan(shown, setup, folders),
        Some(Form::Servers { file, paper }) => {
            install_tools::servers(row, (shown, setup), folders, (file, paper))
        }
        Some(Form::Toml(file)) => install_tools::toml(row, shown, folders, file),
        None => Err(unknown_platform(name)),
    }
}
