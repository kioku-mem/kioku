//! Where the window and the automatic compact come from in the settings of the platform: four files in an order, the
//! folders that say where they are, the ones that are skipped because they cannot be used, the switch that turns the
//! compact off, and the window of each model before the one of all.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use window::{MODEL, Res, Window};

const USER_DIR: &str = "CLAUDE_CONFIG_DIR";
const PROJECT_DIR: &str = "CLAUDE_PROJECT_DIR";
const ENV_WINDOW: &str = "CLAUDE_CODE_AUTO_COMPACT_WINDOW";

fn window_of(n: u64) -> String {
    format!(r#"{{"autoCompactWindow": {n}}}"#)
}

// the settings of the user are in the folder that `CLAUDE_CONFIG_DIR` says and, without it, in the folder `.claude` of the
// home of the process.
#[test]
fn the_settings_of_the_user_are_in_the_folder_of_the_variable_or_in_dot_claude() -> Res<()> {
    let win = Window::new()?;
    win.threshold_is(400_000, &[], MODEL)?;
    let dot = win.sandbox.user_home().join(".claude");
    std::fs::create_dir_all(&dot)?;
    std::fs::write(dot.join("settings.json"), window_of(433_000))?;
    win.user(&window_of(150_000))?;
    win.threshold_is(400_000, &[(USER_DIR, "")], MODEL)?;
    win.threshold_is(117_000, &[], MODEL)
}

// the order is user, project, local and managed, and the last one wins; the environment wins over all of them, and a
// managed file that is not there is not read.
#[test]
fn the_files_are_read_in_their_order() -> Res<()> {
    let win = Window::new()?;
    win.project_file(&window_of(300_000))?;
    win.threshold_is(267_000, &[], MODEL)?;
    win.local_file(&window_of(200_000))?;
    win.threshold_is(167_000, &[], MODEL)?;
    win.managed_file(&window_of(150_000))?;
    win.threshold_is(117_000, &[], MODEL)?;
    win.threshold_is(267_000, &[(ENV_WINDOW, "300000")], MODEL)?;
    std::fs::remove_file(&win.managed)?;
    win.threshold_is(167_000, &[], MODEL)
}

// without `CLAUDE_PROJECT_DIR` the project is the folder of the call.
#[test]
fn without_a_project_variable_the_project_is_the_folder_of_the_call() -> Res<()> {
    let win = Window::new()?;
    let house = win.sandbox.house().join(".claude");
    std::fs::create_dir_all(&house)?;
    std::fs::write(house.join("settings.json"), window_of(300_000))?;
    win.threshold_is(267_000, &[(PROJECT_DIR, "")], MODEL)?;
    win.threshold_is(400_000, &[], MODEL)
}

// a file that is not JSON, that is not an object, or that has a window that is not usable is skipped and the one below
// it counts: a text, a decimal, a boolean, less than 100000; exactly 100000 is good and more than a million falls to it.
#[test]
fn a_file_that_cannot_be_used_is_skipped() -> Res<()> {
    let win = Window::new()?;
    for bad in [
        "{broken",
        "[1, 2]",
        "",
        "null",
        r#"{"autoCompactWindow": "big"}"#,
        r#"{"autoCompactWindow": 300000.5}"#,
        r#"{"autoCompactWindow": true}"#,
        r#"{"autoCompactWindow": 50000}"#,
        r#"{"autoCompactWindow": 99999}"#,
        r#"{"autoCompactWindow": -300000}"#,
    ] {
        win.project_file(bad)?;
        win.threshold_is(400_000, &[], MODEL)
            .map_err(|e| format!("{bad:?}: {e}"))?;
    }
    win.project_file(&window_of(100_000))?;
    win.threshold_is(67_000, &[], MODEL)?;
    win.project_file("{}")?;
    win.user(&window_of(5_000_000))?;
    win.threshold_is(967_000, &[], MODEL)
}

// a settings folder that is a file, and a settings file that is a folder, are not read and do not stop the others.
#[test]
fn a_settings_file_that_is_a_folder_is_skipped() -> Res<()> {
    let win = Window::new()?;
    let path = win.project.join(".claude").join("settings.json");
    std::fs::create_dir_all(&path)?;
    win.threshold_is(400_000, &[], MODEL)
}

// the first file that says something about the automatic compact with a boolean decides: false turns it off, true turns it
// on over the others, and what is not a boolean says nothing.
#[test]
fn the_switch_of_the_automatic_compact_is_the_first_that_says_it() -> Res<()> {
    let win = Window::new()?;
    win.user(r#"{"autoCompactWindow": 433000, "autoCompactEnabled": false}"#)?;
    win.no_threshold(&[], MODEL)?;
    win.project_file(r#"{"autoCompactEnabled": true}"#)?;
    win.threshold_is(400_000, &[], MODEL)?;
    win.project_file(r#"{"autoCompactEnabled": "no"}"#)?;
    win.no_threshold(&[], MODEL)?;
    win.project_file(r#"{"autoCompactEnabled": true}"#)?;
    win.managed_file(r#"{"autoCompactEnabled": false}"#)?;
    win.no_threshold(&[], MODEL)
}

// the window of each model comes before the one of all in the same file: it is the model of the last real message of the
// record, compared letter by letter; `auto` is the window of the model and ends the search; one that is below 100000 is
// skipped and the one of all holds.
#[test]
fn the_window_of_a_model_comes_before_the_one_of_all() -> Res<()> {
    let win = Window::new()?;
    win.user(
        r#"{"autoCompactWindow": 433000, "modelSettings": {"claude-opus-5-5": {"autoCompactWindow": 300000},
        "claude-sonnet-5": {"autoCompactWindow": "auto"}, "claude-fable-5": {"autoCompactWindow": 50000}}}"#,
    )?;
    win.threshold_is(267_000, &[], "claude-opus-5-5")?;
    win.threshold_is(400_000, &[], "claude-haiku-5-5")?;
    win.threshold_is(400_000, &[], "claude-Opus-5-5")?;
    win.threshold_is(967_000, &[], "claude-sonnet-5")?;
    win.threshold_is(400_000, &[], "claude-fable-5")?;
    win.user(r#"{"modelSettings": {"claude-opus-5-5": {"autoCompactWindow": 100000}}}"#)?;
    win.threshold_is(67_000, &[], "claude-opus-5-5")?;
    // `auto` ends the search: neither the window of all in that file nor the files below it are looked at
    win.managed_file(r#"{"modelSettings": {"claude-opus-5-5": {"autoCompactWindow": "auto"}}}"#)?;
    win.threshold_is(967_000, &[], "claude-opus-5-5")?;
    win.managed_file(r#"{"autoCompactWindow": 300000}"#)?;
    win.threshold_is(267_000, &[], "claude-opus-5-5")
}
