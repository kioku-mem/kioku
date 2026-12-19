//! What `kioku admin sync` would do, decided by reading the files and writing nothing: the entries that the installer would
//! write now (the same code as `install`, for the agent and the house of the manifest and the program that runs) are put
//! against what the manifest says it wrote and against what the files hold.

use crate::admin_detect::app_data;
use crate::admin_hookup::{NO_MCP_NOTE, Setup, written_home};
use crate::failure::Failure;
use crate::hookup_opencode::OpenCodeLine;
use crate::install_agents::hookup_of;
use crate::install_disk::writable;
use crate::install_file::{Body, Target, Verdict, judge, shown};
use crate::install_manifest::{not_understood, path_in};
use crate::install_modes::Wanted;
use crate::install_other::Watch;
use crate::install_plan::{Folders, build};
use crate::install_sha::{of_bytes, of_value};
use crate::install_state::folder_of;
use crate::install_toml;
use crate::session::current_dir;
use crate::sync_edit::{Edit, json, text};
use crate::uninstall_manifest::{Kind, Loaded, Record};
use serde_json::{Map, Value};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The program, the house and the home folder that the run is made for.
pub(crate) struct Program<'a> {
    pub(crate) exe: &'a str,
    pub(crate) mcp: Option<&'a str>,
    pub(crate) home: &'a str,
    pub(crate) user: &'a Path,
    /// The agents that the run wants for each platform, when it is a change of mode; the manifest's agents when it is none.
    pub(crate) wanted: Option<&'a Wanted>,
}

/// A file of the manifest and what comes of it.
pub(crate) struct Item<'a> {
    pub(crate) record: &'a Record,
    pub(crate) edit: Edit,
    /// The SHA-256 of the file as it was read, none when it was not there or was empty.
    pub(crate) sha: Option<String>,
    /// Whether the file is there.
    pub(crate) there: bool,
}

/// All the files of the run, the notes, and the server that has to be put again in Claude Code.
pub(crate) struct Plan<'a> {
    pub(crate) items: Vec<Item<'a>>,
    pub(crate) notes: Vec<String>,
    pub(crate) server: Option<Value>,
    /// Whether a run had Claude Code add the server, so that this one puts it again by the same command; when not, the owner
    /// does it by hand.
    pub(crate) runs: bool,
    /// Whether any platform was left out because one of its files could not be read or written.
    pub(crate) skipped: bool,
}

/// The folder of a platform, as the manifest says where its files are; the usual one when the run does not take it. The
/// folders of the other tools are where their variables and their table say, as for an install.
fn folders_of(records: &[&Record], user: &Path) -> Result<Folders, Failure> {
    let of = |platform: &str| {
        records
            .iter()
            .find(|record| record.platform == platform)
            .map(|record| &record.path)
    };
    // The paper of a tool is in the folder `rules` of the folder of the tool.
    let folder = |platform: &str, usual: PathBuf| {
        of(platform)
            .and_then(|path| path.parent())
            .map(|dir| match dir.file_name().and_then(|name| name.to_str()) {
                Some("rules") => dir.parent().unwrap_or(dir),
                _ => dir,
            })
            .map_or(usual, Path::to_path_buf)
    };
    let cwd = current_dir()?;
    let opencode = of("opencode")
        .and_then(
            |path| match path.file_name().and_then(|name| name.to_str()) {
                Some("index.js") => path.ancestors().nth(3),
                Some("kioku.js") => path.ancestors().nth(2),
                _ => path.parent(),
            },
        )
        .map(Path::to_path_buf)
        .or_else(|| crate::install_folders::opencode_dir(Some(user), &cwd))
        .unwrap_or_else(|| user.join(".config").join("opencode"));
    Ok(Folders {
        claude: folder("claude-code", user.join(".claude")),
        claude_given: None,
        gemini: folder("antigravity", user.join(".gemini").join("config")),
        opencode,
        user: user.to_path_buf(),
        app_data: app_data(),
        cwd,
    })
}

/// What comes of one file, or the cause that stops the run.
fn item<'a>(target: &Target, record: &'a Record, program: &str) -> Result<Item<'a>, String> {
    let found = std::fs::read(&target.path).ok();
    let sha = found
        .as_deref()
        .filter(|bytes| !bytes.is_empty())
        .map(of_bytes);
    let there = found.is_some();
    let edit = match &target.body {
        Body::File { bytes: wanted, .. } => {
            if !writable(&target.path) {
                return Err("cannot be written".to_owned());
            }
            let entry = record.entries.iter().find(|entry| entry.kind == Kind::File);
            text(wanted, found.as_deref(), entry)
        }
        // A switch that the install turned off is left as it is: sync writes the block again and nothing else.
        Body::Toml { block: None, .. } => Edit::default(),
        Body::Toml {
            block: Some(block), ..
        } => {
            if !writable(&target.path) {
                return Err("cannot be written".to_owned());
            }
            let entry = record
                .entries
                .iter()
                .find(|entry| entry.kind == Kind::Block);
            install_toml::again(block, found.as_deref(), entry)?
        }
        Body::Json(wants) => {
            let probe = Target {
                path: target.path.clone(),
                body: Body::Json(Vec::new()),
                hooks: false,
                stop: target.stop.clone(),
                shows: Vec::new(),
                watch: Watch::Nothing,
                adopt: false,
                known: Vec::new(),
                refill: false,
                theirs: None,
            };
            if let Verdict::Manual(cause) | Verdict::Refused(cause) = judge(&probe).verdict {
                return Err(cause);
            }
            let root = match found.as_deref().filter(|bytes| !bytes.is_empty()) {
                Some(bytes) => match serde_json::from_slice::<Value>(bytes) {
                    Ok(Value::Object(top)) => top,
                    _ => return Err("is not a JSON object".to_owned()),
                },
                None => Map::new(),
            };
            json(wants, root, (&record.entries, program))?
        }
    };
    Ok(Item {
        record,
        edit,
        sha,
        there,
    })
}

/// The refusal that says every file that stops the run.
fn refusal(problems: &[String]) -> Option<Failure> {
    let (first, others) = problems.split_first()?;
    let mut message = first.clone();
    for other in others {
        write!(message, "\nhint: also {other}").ok();
    }
    Some(Failure::refused(message))
}

/// Which `OpenCode` release line the manifest holds: V1 when it recorded `plugins/kioku.js`, `V1Early` when it recorded
/// `mcp.kioku` without a plugin, otherwise V2.
fn opencode_line(chosen: &[&Record]) -> OpenCodeLine {
    let has_v1_plugin = chosen
        .iter()
        .any(|record| record.platform == "opencode" && record.path.ends_with("kioku.js"));
    if has_v1_plugin {
        return OpenCodeLine::V1;
    }
    let has_v1_mcp = chosen.iter().any(|record| {
        record.platform == "opencode"
            && record
                .entries
                .iter()
                .any(|entry| entry.kind == Kind::Key && entry.place == "mcp.kioku")
    });
    if has_v1_mcp {
        OpenCodeLine::V1Early
    } else {
        OpenCodeLine::V2
    }
}

/// The plan for the files of `chosen`. A file that the manifest has and that cannot be read as it is stops the run, unless
/// `skip_broken` is set, in which case that platform is left out so the healthy ones still move.
pub(crate) fn make<'a>(
    loaded: &Loaded,
    chosen: &[&'a Record],
    program: &Program<'_>,
    skip_broken: bool,
) -> Result<Plan<'a>, Failure> {
    let folders = folders_of(chosen, program.user)?;
    let mut names: Vec<&str> = Vec::new();
    for record in chosen {
        if !names.contains(&record.platform.as_str()) {
            names.push(&record.platform);
        }
    }
    let moved = program.exe != loaded.executable || program.home != loaded.house;
    let (mut items, mut problems) = (Vec::new(), Vec::new());
    let (mut notes, mut server, mut skipped) = (Vec::new(), None, false);
    for name in names {
        let held = loaded.agent_of(name);
        let wanted = program.wanted.and_then(|wanted| wanted.of(name));
        let Some(agent) = wanted.or(held) else {
            return Err(not_understood(&path_in(&folder_of(program.user))));
        };
        let opencode = if name == "opencode" {
            opencode_line(chosen)
        } else {
            OpenCodeLine::V2
        };
        let setup = Setup {
            agent,
            home: written_home(program.home, Some(program.user)),
            exe: program.exe,
            mcp: program.mcp,
            hooks: true,
            opencode,
        };
        let shown_by_hookup = hookup_of(name, &setup)?;
        if shown_by_hookup.notes.iter().any(|note| note == NO_MCP_NOTE)
            && !notes.contains(&NO_MCP_NOTE.to_owned())
        {
            notes.push(NO_MCP_NOTE.to_owned());
        }
        let built = build(name, (&shown_by_hookup, &setup), &folders)?;
        let (mut tool_items, mut tool_problems) = (Vec::new(), Vec::new());
        for target in &built.files {
            let ours = chosen
                .iter()
                .find(|record| record.platform == name && record.path == target.path);
            let Some(record) = ours else {
                continue;
            };
            match item(target, record, &loaded.executable) {
                Ok(done) => tool_items.push(done),
                Err(cause) => tool_problems.push(format!("{} {cause}", shown(&target.path))),
            }
        }
        if !tool_problems.is_empty() {
            if skip_broken {
                skipped = true;
            } else {
                problems.extend(tool_problems);
            }
            continue;
        }
        items.extend(tool_items);
        if moved || agent != held.unwrap_or_default() {
            let next = built.server.filter(|value| {
                loaded
                    .server
                    .as_ref()
                    .is_none_or(|added| added.sha != of_value(value))
            });
            server = server.or(next);
        }
    }
    match refusal(&problems) {
        Some(failure) => Err(failure),
        None => Ok(Plan {
            items,
            notes,
            server,
            runs: loaded.server.is_some(),
            skipped,
        }),
    }
}
