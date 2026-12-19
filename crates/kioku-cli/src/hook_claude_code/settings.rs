//! The settings files of Claude Code that the threshold of the compact reads: four files, from the one that binds most to
//! the one that binds least. A file that is not there, cannot be read, is not JSON or is not an object is skipped.

use super::figures::{MANAGED_SETTINGS_LINUX, MANAGED_SETTINGS_MACOS, MANAGED_SETTINGS_WINDOWS};
use kioku_core::platform::USER_HOME_VAR;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// One settings file: an object.
pub(super) type Settings = Map<String, Value>;

/// Reads a variable of the environment as text; `None` when it is not set or is not UTF-8.
pub(super) type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The variable that points to the managed settings.
const MANAGED_VAR: &str = "KIOKU_MANAGED_SETTINGS";
/// The variable that names the root of the project.
const PROJECT_VAR: &str = "CLAUDE_PROJECT_DIR";
/// The variable that names the folder of the settings of the user.
const USER_VAR: &str = "CLAUDE_CONFIG_DIR";

fn non_empty(env: Env<'_>, name: &str) -> Option<String> {
    env(name).filter(|value| !value.is_empty())
}

/// The default path of the managed settings of Claude Code for `os` (`std::env::consts::OS`).
pub(super) fn managed_settings_path(os: &str) -> &'static str {
    match os {
        "macos" => MANAGED_SETTINGS_MACOS,
        "windows" => MANAGED_SETTINGS_WINDOWS,
        _ => MANAGED_SETTINGS_LINUX,
    }
}

/// The places of the settings: managed, local, project and user. The project is the folder the variable says or the folder
/// of the call; the user is the folder the variable says or the folder `.claude` of the home of the process.
pub(super) fn places(env: Env<'_>, call_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut found = vec![non_empty(env, MANAGED_VAR).map_or_else(
        || PathBuf::from(managed_settings_path(std::env::consts::OS)),
        PathBuf::from,
    )];
    let project = non_empty(env, PROJECT_VAR)
        .map(PathBuf::from)
        .or_else(|| call_dir.map(Path::to_path_buf));
    if let Some(root) = project {
        found.push(root.join(".claude").join("settings.local.json"));
        found.push(root.join(".claude").join("settings.json"));
    }
    let user = non_empty(env, USER_VAR)
        .map(PathBuf::from)
        .or_else(|| non_empty(env, USER_HOME_VAR).map(|home| PathBuf::from(home).join(".claude")));
    if let Some(folder) = user {
        found.push(folder.join("settings.json"));
    }
    found
}

fn read(path: &Path) -> Option<Settings> {
    if !path.metadata().ok()?.is_file() {
        return None;
    }
    match serde_json::from_slice::<Value>(&std::fs::read(path).ok()?).ok()? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// The settings files that can be read, from the one that binds most to the one that binds least.
pub(super) fn load(env: Env<'_>, call_dir: Option<&Path>) -> Vec<Settings> {
    places(env, call_dir)
        .iter()
        .filter_map(|path| read(path))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    // the order of the places, and where each one is when the variables are given and when they are not.
    #[test]
    fn the_places_are_managed_local_project_and_user() {
        let given = [
            (MANAGED_VAR, "/m/managed.json"),
            (PROJECT_VAR, "/p"),
            (USER_VAR, "/u"),
        ];
        let places = places(&with(&given), Some(Path::new("/call")));
        let want = [
            "/m/managed.json",
            "/p/.claude/settings.local.json",
            "/p/.claude/settings.json",
            "/u/settings.json",
        ];
        assert_eq!(places, want.map(PathBuf::from));
        let bare = [(USER_HOME_VAR, "/h")];
        let places = super::places(&with(&bare), Some(Path::new("/call")));
        let want = [
            managed_settings_path(std::env::consts::OS),
            "/call/.claude/settings.local.json",
            "/call/.claude/settings.json",
            "/h/.claude/settings.json",
        ];
        assert_eq!(places, want.map(PathBuf::from));
        let empty = [
            (MANAGED_VAR, ""),
            (PROJECT_VAR, ""),
            (USER_VAR, ""),
            (USER_HOME_VAR, ""),
        ];
        let places = super::places(&with(&empty), None);
        assert_eq!(
            places,
            [PathBuf::from(managed_settings_path(std::env::consts::OS))]
        );
    }

    // each operating system maps to its documented Claude Code managed-settings path, and KIOKU_MANAGED_SETTINGS loads
    // a real file before project and user settings.
    #[test]
    fn managed_settings_path_matches_each_operating_system() {
        assert_eq!(
            managed_settings_path("linux"),
            "/etc/claude-code/managed-settings.json"
        );
        assert_eq!(
            managed_settings_path("macos"),
            "/Library/Application Support/ClaudeCode/managed-settings.json"
        );
        assert_eq!(
            managed_settings_path("windows"),
            r"C:\Program Files\ClaudeCode\managed-settings.json"
        );

        let dir = std::env::temp_dir().join(format!("kioku-managed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let managed = dir.join("managed-settings.json");
        std::fs::write(&managed, r#"{"autoCompactEnabled": false}"#).expect("a file");
        let managed_text = managed.to_string_lossy().into_owned();
        let pairs = [(MANAGED_VAR, managed_text.as_str())];
        let loaded = load(&with(&pairs), None);
        assert_eq!(loaded.len(), 1);
        assert_eq!(
            loaded.first().and_then(|map| map.get("autoCompactEnabled")),
            Some(&Value::Bool(false))
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    // a file that is a folder, missing, broken or not an object is skipped; an object is read.
    #[test]
    fn what_cannot_be_read_is_skipped() {
        let dir = std::env::temp_dir().join(format!("kioku-settings-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder")).expect("a folder");
        let write = |name: &str, text: &str| {
            std::fs::write(dir.join(name), text).expect("a file");
            dir.join(name)
        };
        assert!(read(&dir.join("folder")).is_none());
        assert!(read(&dir.join("missing")).is_none());
        assert!(read(&write("broken", "{broken")).is_none());
        assert!(read(&write("list", "[1]")).is_none());
        assert!(read(&write("empty", "")).is_none());
        let object = read(&write("good", r#"{"a": 1}"#)).expect("an object");
        assert_eq!(object.get("a"), Some(&Value::from(1)));
        std::fs::remove_dir_all(&dir).ok();
    }
}
