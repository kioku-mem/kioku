//! The plan of the tools that `hookup` has no code of its own for: the server for assistants in the file where the tool
//! reads its servers, and the paper of Kioku where the tool loads its rules, under the header that the tool needs.

use crate::admin_hookup::{Setup, Shown};
use crate::failure::Failure;
use crate::install_agents::Platform;
use crate::install_file::{Body, Target, shown as shown_path};
use crate::install_folders::Folders;
use crate::install_memory;
use crate::install_other::Watch;
use crate::install_paper::{self, Paper};
use crate::install_plan::{Built, odd, server_line, server_of, servers_file, target};
use crate::install_toml;
use std::path::PathBuf;

/// The folder of the settings of the tool of `row`, or the refusal that says it is not known.
fn folder(row: &Platform, folders: &Folders) -> Result<PathBuf, Failure> {
    folders.of(row).ok_or_else(|| {
        Failure::refused(format!(
            "the folder of the settings of {} is not known: APPDATA is not set",
            row.name
        ))
    })
}

/// The paper of a tool, at the place that `paper` says from `dir`, the folder of its settings, or from the home folder.
fn paper_of(paper: &Paper, dir: &std::path::Path, setup: &Setup<'_>, folders: &Folders) -> Target {
    let root = if paper.home { &folders.user } else { dir };
    let path = root.join(paper.path);
    let text = install_paper::under(paper, setup.agent, setup.exe, setup.mcp.is_some());
    let mut file = target(path, Body::text(text), false, Vec::new(), Watch::Nothing);
    if paper.shared {
        file.theirs = Some(format!(
            "{} is the user's, so the paper of Kioku is not written in it",
            shown_path(&file.path)
        ));
    }
    file
}

/// The server in `mcpServers` of the file of JSON `file` in the folder of the settings of the tool, and its paper when it
/// loads one.
pub(crate) fn servers(
    row: &Platform,
    (shown, setup): (&Shown, &Setup<'_>),
    folders: &Folders,
    (file, paper): (&str, Option<Paper>),
) -> Result<Built, Failure> {
    let dir = folder(row, folders)?;
    let mut files: Vec<Target> = servers_file(shown, dir.join(file))?.into_iter().collect();
    if let (Some(off), Some(Body::Json(wants))) = (
        install_memory::json_off(row.name),
        files.first_mut().map(|file| &mut file.body),
    ) {
        wants.push(off);
    }
    files.extend(paper.map(|paper| paper_of(&paper, &dir, setup, folders)));
    files.extend(install_memory::terminal(row.name, &folders.user));
    Ok(Built {
        files,
        server: None,
    })
}

/// The server in a block of TOML at the end of the file `file` in the folder of the settings of the tool, when `hookup`
/// shows a server, and the switch of the memory of the tool in the same file.
pub(crate) fn toml(
    row: &Platform,
    shown: &Shown,
    folders: &Folders,
    file: &str,
) -> Result<Built, Failure> {
    let dir = folder(row, folders)?;
    let server = server_of(shown, &["mcpServers", "kioku"])?;
    let block = (server.as_ref())
        .map(|server| install_toml::block(server).ok_or_else(|| odd("mcp")))
        .transpose()?;
    let lines = server.iter().map(server_line).collect();
    let body = Body::Toml {
        block,
        off: install_memory::toml_off(row.name),
    };
    Ok(Built {
        files: vec![target(dir.join(file), body, false, lines, Watch::Nothing)],
        server: None,
    })
}
