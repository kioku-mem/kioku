//! The house that the settings write: the absolute and resolved path that every other command finds, and never the folder
//! where the hookup ran or the text of `KIOKU_HOME` as it was written. It is the same in the commands of the hooks (the
//! last word of a hook of Claude Code, in double quotes at the end of a line of Antigravity), in the plugin and in the
//! environment of the program for assistants, on the three platforms.
#![cfg(unix)]
#![allow(
    clippy::indexing_slicing,
    reason = "a missing key of a JSON value is a failure of the test, and it says where"
)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{Rig, Shown, commands};
use std::path::Path;

const PLATFORMS: [&str; 3] = ["claude-code", "antigravity", "opencode"];

/// Checks that every place of a setting where the house is written has `house`.
fn says_the_house(shown: &Shown, house: &str, form: &str) -> TestResult {
    let exe = &shown.exe;
    match shown.platform.as_str() {
        "opencode" => {
            let plugin = &shown.block("plugin")?.body;
            assert!(
                plugin.contains(&format!("const HOME_DIR = \"{house}\"\n")),
                "{form}"
            );
            let mcp = shown.block("mcp")?.json()?;
            assert_eq!(
                mcp["mcp"]["servers"]["kioku"]["environment"]["KIOKU_HOME"], house,
                "{form}"
            );
        }
        platform => {
            let name = if platform == "claude-code" {
                "settings"
            } else {
                "hooks"
            };
            let found = commands(&shown.block(name)?.json()?);
            let hooks: Vec<&(String, u64)> =
                found.iter().filter(|(c, _)| c.contains(" hook ")).collect();
            assert_eq!(
                hooks.len(),
                if platform == "claude-code" { 7 } else { 4 },
                "{form}"
            );
            for (command, _) in hooks {
                // the hooks of Claude Code are the program and its words, which end with the house; the lines of
                // Antigravity have the program and the house in double quotes
                let written = if platform == "claude-code" {
                    command.starts_with(&format!("{exe} hook "))
                        && command.ends_with(&format!(" --agent bo --home {house}"))
                } else {
                    command.starts_with(&format!("\"{exe}\" hook "))
                        && command.ends_with(&format!(" --agent bo --home \"{house}\""))
                };
                assert!(written, "{form}: {command}");
            }
            let mcp = shown.block("mcp")?.json()?;
            assert_eq!(
                mcp["mcpServers"]["kioku"]["env"]["KIOKU_HOME"], house,
                "{form}"
            );
            assert_eq!(
                mcp["mcpServers"]["kioku"]["env"]["KIOKU_AGENT"], "bo",
                "{form}"
            );
        }
    }
    Ok(())
}

/// Runs the hookup as the owner from `dir` with `KIOKU_HOME` as given (`None` for none) and checks the house it writes.
fn check(rig: &Rig, form: &str, home: Option<&str>, dir: &Path, house: &str) -> TestResult {
    for platform in PLATFORMS {
        let call = rig
            .call(&["admin", "hookup", platform, "--agent", "bo"])
            .dir(dir);
        let out = match home {
            Some(text) => call.home_var(text).run()?,
            None => call.no_home().run()?,
        };
        says_the_house(&hookup::parse(&out)?, house, form)?;
    }
    Ok(())
}

// four ways of naming the house give the same resolved path: from a folder inside it with no variable, with a relative
// variable, with `/./` and a bar at the end, and through a link.
#[test]
fn the_house_is_the_resolved_path_in_its_four_forms() -> TestResult {
    let rig = Rig::new(true)?;
    let house = std::fs::canonicalize(rig.sandbox.house())?;
    let text = house.display().to_string();
    let root = rig.sandbox.root().to_path_buf();
    check(
        &rig,
        "inside the house, no variable",
        None,
        &house.join("projects").join("app"),
        &text,
    )?;
    check(&rig, "a relative variable", Some("house"), &root, &text)?;
    let dotted = format!("{}/./house/", root.display());
    check(
        &rig,
        "dots and a bar",
        Some(&dotted),
        &rig.sandbox.outside(),
        &text,
    )?;
    let link = root.join("link-to-house");
    std::os::unix::fs::symlink(&house, &link)?;
    check(
        &rig,
        "a link",
        Some(&link.display().to_string()),
        &rig.sandbox.outside(),
        &text,
    )?;
    Ok(())
}
