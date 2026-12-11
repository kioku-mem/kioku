//! What a package adds to the plan of one platform: a file of the plan for each of its files, and its settings among the
//! wants of the file of settings that the installer already writes for the platform, so that the file is written once.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_file::{Body, Target, Want};
use crate::install_other::Watch;
use crate::install_package::{Adds, Package, Setting};
use crate::install_plan::Folders;
use serde_json::Value;
use std::path::Path;

/// The mark that a text of the settings of a package has where the folder of the settings of the platform goes.
pub(crate) const MARK: &str = "{{agent_dir}}";

/// The folder of the settings of a platform.
pub(crate) fn folder_of<'a>(platform: &str, folders: &'a Folders) -> &'a Path {
    match platform {
        "claude-code" => &folders.claude,
        "antigravity" => &folders.gemini,
        _ => &folders.opencode,
    }
}

/// The value with the mark in each of its texts changed for `dir`.
fn marked(value: &Value, dir: &str) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace(MARK, dir)),
        Value::Array(list) => Value::Array(list.iter().map(|item| marked(item, dir)).collect()),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(name, item)| (name.clone(), marked(item, dir)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Whether the path `relative` under `base` leads out of it by a link: a part of it that is there is out of `base` once its
/// links are followed, or is a link that leads nowhere.
fn leaves(base: &Path, relative: &Path) -> bool {
    let Ok(root) = std::fs::canonicalize(base) else {
        return false;
    };
    let mut here = base.to_path_buf();
    for part in relative.components() {
        here.push(part);
        match std::fs::canonicalize(&here) {
            Ok(real) if !real.starts_with(&root) => return true,
            Ok(_) => {}
            Err(_) => return std::fs::symlink_metadata(&here).is_ok(),
        }
    }
    false
}

/// The want of one entry of the settings, with its texts marked for `dir`, and the lines that show it.
fn want_of(setting: &Setting, name: &str, dir: &str) -> (Want, Vec<String>) {
    let place = setting.place.clone();
    let line = |kind: &str, at: String, value: &Value| {
        plain(&format!("  package {name} | {kind} {at} | {value}"))
    };
    match &setting.adds {
        Adds::Keys(pairs) => {
            let pairs: Vec<(String, Value)> = (pairs.iter())
                .map(|(key, value)| (key.clone(), marked(value, dir)))
                .collect();
            let lines = (pairs.iter())
                .map(|(key, value)| {
                    let full: Vec<&str> = place
                        .iter()
                        .map(String::as_str)
                        .chain([key.as_str()])
                        .collect();
                    line("key", full.join("."), value)
                })
                .collect();
            (Want::Keys { place, pairs }, lines)
        }
        Adds::Items(items) => {
            let items: Vec<Value> = items.iter().map(|item| marked(item, dir)).collect();
            let lines = (items.iter())
                .map(|item| line("item", place.join("."), item))
                .collect();
            (Want::Items { place, items }, lines)
        }
    }
}

/// Adds to `files`, the plan of `platform`, what the package has for it.
///
/// # Errors
/// Refuses the whole package when a file of it goes out of the folder of the platform by a link, or to a place that another
/// file of the plan goes to.
pub(crate) fn add(
    package: &Package,
    platform: &str,
    folders: &Folders,
    files: &mut Vec<Target>,
) -> Result<(), Failure> {
    let dir = folder_of(platform, folders);
    let mine = |agents: &[String]| agents.iter().any(|agent| agent == platform);
    for item in package.files.iter().filter(|item| mine(&item.agents)) {
        let shown = item.target.display();
        if leaves(dir, &item.target) {
            let what =
                format!("the target {shown} leads out of the folder of {platform} by a link");
            return Err(package.refuse(&what));
        }
        let path = dir.join(&item.target);
        if files.iter().any(|target| target.path == path) {
            return Err(package.refuse(&format!("two files go to {shown} in {platform}")));
        }
        files.push(Target {
            path,
            body: Body::File {
                bytes: item.bytes.clone(),
                mode: Some(item.mode),
            },
            hooks: false,
            stop: None,
            shows: vec![plain(&format!(
                "  package {} | from {}",
                package.name, item.source
            ))],
            watch: Watch::Nothing,
            adopt: false,
            known: Vec::new(),
        });
    }
    let text = dir.to_string_lossy();
    for setting in package
        .settings
        .iter()
        .filter(|setting| setting.agent == platform)
    {
        let (want, lines) = want_of(setting, &package.name, &text);
        let found = files
            .iter_mut()
            .find(|target| settings_of(platform, dir, target));
        let Some(Target {
            body: Body::Json(wants),
            shows,
            ..
        }) = found
        else {
            return Err(package.refuse(&format!("{platform} has no file of settings in the plan")));
        };
        wants.push(want);
        shows.extend(lines);
    }
    Ok(())
}

/// Whether the file of the plan is the file of settings that the installer writes for `platform` in its folder `dir`.
fn settings_of(platform: &str, dir: &Path, target: &Target) -> bool {
    let names: &[&str] = match platform {
        "claude-code" => &["settings.json"],
        "antigravity" => &["hooks.json"],
        _ => &["opencode.json", "opencode.jsonc"],
    };
    let name = target.path.file_name().and_then(|name| name.to_str());
    target.path.parent() == Some(dir) && name.is_some_and(|name| names.contains(&name))
}
