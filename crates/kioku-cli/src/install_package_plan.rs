//! What a package adds to the plan of one platform: a file of the plan for each of its files, and its settings among the
//! wants of the file of settings that the installer already writes for the platform, so that the file is written once.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_file::{Body, Target, Want};
use crate::install_fill::fill;
use crate::install_other::Watch;
use crate::install_package::{Adds, Package, SETTINGS, Setting};
use crate::install_plan::Folders;
use crate::install_questions::ANSWER;
use crate::install_requires_run::Marks;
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

/// The marks of the settings of a package, each with what it becomes: the folder of the platform, and each answer.
pub(crate) fn pairs_of(package: &Package, dir: &Path) -> Vec<(String, String)> {
    let mut pairs = vec![(MARK.to_owned(), dir.to_string_lossy().into_owned())];
    for (id, value) in &package.answers.values {
        pairs.push((format!("{{{{{ANSWER}{id}}}}}"), value.clone()));
    }
    pairs
}

/// The value with the marks in each of its texts changed for what they become.
fn marked(value: &Value, pairs: &[(String, String)]) -> Value {
    match value {
        Value::String(text) => Value::String(
            (pairs.iter()).fold(text.clone(), |text, (mark, to)| text.replace(mark, to)),
        ),
        Value::Array(list) => Value::Array(list.iter().map(|item| marked(item, pairs)).collect()),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(name, item)| (name.clone(), marked(item, pairs)))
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

/// The want of one entry of the settings, with its texts marked by `pairs`, and the lines that show it.
pub(crate) fn want_of(
    setting: &Setting,
    name: &str,
    pairs: &[(String, String)],
) -> (Want, Vec<String>) {
    let place = setting.place.clone();
    let line = |kind: &str, at: String, value: &Value| {
        plain(&format!("  package {name} | {kind} {at} | {value}"))
    };
    match &setting.adds {
        Adds::Keys(found) => {
            let found: Vec<(String, Value)> = (found.iter())
                .map(|(key, value)| (key.clone(), marked(value, pairs)))
                .collect();
            let lines = (found.iter())
                .map(|(key, value)| {
                    let full: Vec<&str> = place
                        .iter()
                        .map(String::as_str)
                        .chain([key.as_str()])
                        .collect();
                    line("key", full.join("."), value)
                })
                .collect();
            (
                Want::Keys {
                    place,
                    pairs: found,
                },
                lines,
            )
        }
        Adds::Items(items) => {
            let items: Vec<Value> = items.iter().map(|item| marked(item, pairs)).collect();
            let lines = (items.iter())
                .map(|item| line("item", place.join("."), item))
                .collect();
            (Want::Items { place, items }, lines)
        }
    }
}

/// What the marks of a filled file become in the platform whose agent is `agent` and whose folder is `dir`.
fn filled_by(
    package: &Package,
    (agent, dir): (&str, &Path),
    marks: &Marks<'_>,
) -> Vec<(String, String)> {
    let mut values = vec![
        ("package_dir".to_owned(), package.root.display().to_string()),
        ("user_dir".to_owned(), marks.user.to_owned()),
        ("house_dir".to_owned(), marks.house.to_owned()),
        ("agent_dir".to_owned(), dir.display().to_string()),
        ("owner_name".to_owned(), marks.owner.to_owned()),
        ("agent_name".to_owned(), agent.to_owned()),
    ];
    for (id, value) in &package.answers.values {
        values.push((format!("{ANSWER}{id}"), value.clone()));
    }
    values
}

/// Adds to `files`, the plan of `platform` whose agent is `agent`, what the package has for it.
///
/// # Errors
/// Refuses the whole package when a file of it goes out of the folder of the platform by a link, or to a place that another
/// file of the plan goes to.
pub(crate) fn add(
    package: &Package,
    (platform, agent): (&str, &str),
    marks: &Marks<'_>,
    files: &mut Vec<Target>,
) -> Result<(), Failure> {
    let dir = folder_of(platform, marks.folders);
    let mine = |agents: &[String]| agents.iter().any(|agent| agent == platform);
    let values = filled_by(package, (agent, dir), marks);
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
        let bytes = if item.fill {
            fill(&item.bytes, &values)
        } else {
            item.bytes.clone()
        };
        files.push(Target {
            path,
            body: Body::File {
                bytes,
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
            refill: item.fill,
            theirs: None,
        });
    }
    let pairs = pairs_of(package, dir);
    for setting in package
        .settings
        .iter()
        .filter(|setting| setting.agent == platform)
    {
        let (want, lines) = want_of(setting, &package.name, &pairs);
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
pub(crate) fn settings_of(platform: &str, dir: &Path, target: &Target) -> bool {
    let names: &[&str] = match platform {
        "claude-code" => &["settings.json"],
        "antigravity" => &["hooks.json"],
        _ => &["opencode.json", "opencode.jsonc"],
    };
    let name = target.path.file_name().and_then(|name| name.to_str());
    target.path.parent() == Some(dir) && name.is_some_and(|name| names.contains(&name))
}

/// A line for each platform that the package has something for and that the run does not take: none of it is written.
pub(crate) fn skipped(package: &Package, chosen: &[&str]) -> Vec<String> {
    let mut lines = Vec::new();
    for (platform, _) in SETTINGS.iter().filter(|(name, _)| !chosen.contains(name)) {
        let files = (package.files.iter())
            .filter(|item| item.agents.iter().any(|agent| agent == platform))
            .count();
        let settings = (package.settings.iter())
            .filter(|setting| setting.agent == *platform)
            .count();
        if files.saturating_add(settings) > 0 {
            lines.push(plain(&format!(
                "the package {} has {files} files and {settings} settings for {platform}, which this run does not take, so they are not written",
                package.name
            )));
        }
    }
    lines
}
