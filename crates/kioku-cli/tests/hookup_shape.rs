//! The form of what `kioku admin hookup` shows (the first line, the executable, the blocks and the notes), that the
//! executable is the one that runs and not one found in a search path, and that showing writes nothing.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{Rig, block_names};
use std::os::unix::fs::symlink;

const PLATFORMS: [&str; 4] = ["claude-code", "antigravity", "opencode", "codex"];

/// The text of "where it goes" of each block, as the contract writes it.
const PLACES: [(&str, &str, &str); 8] = [
    (
        "codex",
        "hooks",
        "~/.codex/hooks.json ($CODEX_HOME/hooks.json) for every project, or .codex/hooks.json in one trusted project",
    ),
    (
        "codex",
        "mcp",
        "~/.codex/config.toml ($CODEX_HOME/config.toml), at the end of the file",
    ),
    (
        "claude-code",
        "settings",
        "~/.claude/settings.json for every project, .claude/settings.json for one project, or .claude/settings.local.json for you alone in one project",
    ),
    (
        "claude-code",
        "mcp",
        ".mcp.json in the root of the project (Claude Code asks the person to approve it the first time the project is opened)",
    ),
    (
        "antigravity",
        "hooks",
        "~/.gemini/config/hooks.json for every workspace, or .agents/hooks.json in one workspace",
    ),
    (
        "antigravity",
        "mcp",
        "~/.gemini/config/mcp_config.json for every workspace, or .agents/mcp_config.json in one workspace",
    ),
    (
        "opencode",
        "plugin",
        "kioku/index.js, a folder named kioku with this file inside, in .opencode/plugins/ of a project or in ~/.config/opencode/plugins/ for every project",
    ),
    (
        "opencode",
        "mcp",
        "opencode.jsonc in the root of the project, or ~/.config/opencode/opencode.jsonc for every project",
    ),
];

const FIRST_VERSION: &str = "if the hooks of the first version of Kioku (the ones that start kioku.sh) are still in that file, take them out first or the opening arrives twice";

/// Every note that each platform says, in its order.
const NOTES: [(&str, &[&str]); 4] = [
    (
        "codex",
        &[
            "add these groups to the hooks that hooks.json already has; do not replace the file",
            "Codex runs a new or changed hook only once it is trusted: open Codex and approve the hooks of Kioku with /hooks",
            "set memories = false under [features] of config.toml, so that Codex keeps no memory of its own",
            "measured with codex-cli 0.179.0: SessionStart and UserPromptSubmit take hookSpecificOutput.additionalContext",
            "Stop answers with decision block and a reason, which Codex reads as the next prompt, as its documentation says; this is not measured with Codex",
        ],
    ),
    (
        "claude-code",
        &[
            "add these groups to the hooks that settings.json already has; do not replace the file",
            FIRST_VERSION,
            "the timeout of SessionEnd is 5 s and goes in settings.json and not in a plugin: Claude Code gives 1.5 s to all the hooks of SessionEnd and raises that only with the timeout of a settings file",
        ],
    ),
    (
        "antigravity",
        &[
            "add the kioku group to the hooks.json that already exists; do not replace the file",
            FIRST_VERSION,
            "measured with agy 1.5.20: an empty object {} in pre-tool-use denies the command, and in pre-invocation it changes nothing",
            "measured with agy: allow leaves the decision to the permission policy, and a policy that asks still asks",
            "measured with agy 1.5.20: a hook that the platform kills at its timeout blocks the command; the hook of Kioku ends by itself before that and allows",
            "measured with agy 1.5.20: a deny of another hook wins over the allow of Kioku",
        ],
    ),
    (
        "opencode",
        &[
            "add the mcp block to the key mcp of opencode.jsonc and keep the plugin in its own folder kioku; do not replace the file",
            "measured with OpenCode 2.4.2: the plugin loads as the folder kioku with index.js, as the single file kioku.js and from the global folder, without Plugin.define",
            "measured with OpenCode 2.4.2: one instance of the plugin runs for each project, and each session receives the drawer of its project",
            "KIOKU_SESSION is set in the terminal of OpenCode only when the hook of its terminal gives the session; this is not measured with OpenCode",
            "not measured with OpenCode: session-compact after a compact, session-end when a session is deleted, and the reminder of work written without Kioku",
        ],
    ),
];

const NO_MCP: &str = "kioku-mcp is not in the same folder as kioku, so there is no mcp block; put the program for assistants next to kioku and run this again";

// each platform says its first line, the executable, its blocks in their order and its notes, and the program for
// assistants is the one next to the executable.
#[test]
fn each_platform_says_the_four_forms_in_their_order() -> TestResult {
    let rig = Rig::new(true)?;
    for platform in PLATFORMS {
        let shown = rig.show(platform, "bo")?;
        assert_eq!(shown.platform, platform);
        assert_eq!(shown.agent, "bo");
        assert_eq!(shown.exe, rig.installed.exe().display().to_string());
        let names: Vec<&str> = shown
            .blocks
            .iter()
            .map(|block| block.name.as_str())
            .collect();
        assert_eq!(names, block_names(platform));
        for block in &shown.blocks {
            assert!(!block.place.is_empty());
            assert!(!block.body.lines().any(|line| line == "end block"));
        }
        assert!(!shown.notes.is_empty());
        let out = rig.raw(platform, "bo", None)?;
        let first = out.stdout.lines().next().unwrap_or_default();
        assert_eq!(first, format!("hookup {platform} | agent bo | 2 blocks"));
    }
    Ok(())
}

// the settings are JSON, and the plugin and the server of Codex are not: each block that is JSON is read as JSON, and
// the server of Codex is the block of TOML that the installer writes at the end of config.toml.
#[test]
fn the_blocks_are_json_except_the_plugin() -> TestResult {
    let rig = Rig::new(true)?;
    for platform in PLATFORMS {
        let shown = rig.show(platform, "bo")?;
        for block in &shown.blocks {
            if platform == "codex" && block.name == "mcp" {
                assert!(
                    block
                        .body
                        .starts_with("# kioku-managed begin\n[mcp_servers.kioku]\ncommand = \""),
                    "{}",
                    block.body
                );
                assert!(block.body.ends_with("# kioku-managed end\n"));
                assert!(block.body.contains("\nKIOKU_AGENT = \"bo\"\n"));
            } else if block.name == "plugin" {
                assert!(serde_json::from_str::<serde_json::Value>(&block.body).is_err());
                assert!(block.body.contains("export default"));
            } else {
                block.json()?;
            }
        }
    }
    Ok(())
}

// without the program for assistants next to the executable there is no block `mcp`, the first line counts one block
// and a note names the program.
#[test]
fn without_the_program_for_assistants_there_is_no_mcp_block() -> TestResult {
    let rig = Rig::new(false)?;
    for platform in PLATFORMS {
        let shown = rig.show(platform, "bo")?;
        assert_eq!(shown.blocks.len(), 1, "{platform}");
        assert!(shown.block("mcp").is_err());
        shown.note_with("kioku-mcp")?;
        let out = rig.raw(platform, "bo", None)?;
        assert_eq!(
            out.stdout.lines().next(),
            Some(format!("hookup {platform} | agent bo | 1 blocks").as_str())
        );
    }
    Ok(())
}

// the executable is the one that runs, resolved: a link is followed, and another `kioku` in the search path does not
// count.
#[test]
fn the_executable_is_the_one_that_runs_and_a_link_is_resolved() -> TestResult {
    let rig = Rig::new(true)?;
    let other = hookup::Installed::new(true)?;
    let links = rig.installed.dir.join("links");
    std::fs::create_dir_all(&links)?;
    std::fs::set_permissions(&links, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    symlink(rig.installed.exe(), links.join("kioku"))?;
    symlink(rig.installed.mcp(), links.join("kioku-mcp"))?;
    for platform in PLATFORMS {
        let out = rig
            .call(&["admin", "hookup", platform, "--agent", "bo"])
            .path(&other.dir.display().to_string())
            .run()?;
        let shown = hookup::parse(&out)?;
        assert_eq!(shown.exe, rig.installed.exe().display().to_string());
        let through = hookup::Call::new(
            &rig.sandbox,
            &links.join("kioku"),
            &["admin", "hookup", platform, "--agent", "bo"],
        )
        .run()?;
        let shown = hookup::parse(&through)?;
        assert_eq!(shown.exe, rig.installed.exe().display().to_string());
        let mcp = shown.block("mcp")?;
        let text = if platform == "codex" {
            mcp.body.clone()
        } else {
            mcp.json()?.to_string()
        };
        assert!(
            text.contains(&rig.installed.mcp().display().to_string()),
            "{text}"
        );
        assert!(!text.contains("links"), "{text}");
    }
    Ok(())
}

// showing the settings writes nothing: not in the base, not in the house, not in the folder of the user, not outside and
// not next to the program; and no folder of a platform appears in the folder of the user.
#[test]
fn showing_writes_nothing() -> TestResult {
    let rig = Rig::new(true)?;
    let before = rig.snapshot()?;
    for platform in PLATFORMS {
        rig.show(platform, "bo")?;
        rig.show(platform, "wil")?;
    }
    assert_eq!(rig.snapshot()?, before);
    let user = rig.sandbox.user_home();
    for name in [
        ".claude",
        ".gemini",
        ".config",
        ".mcp.json",
        ".agents",
        ".codex",
    ] {
        assert!(!user.join(name).exists(), "{name}");
        assert!(!rig.sandbox.house().join(name).exists(), "{name}");
    }
    assert_eq!(std::fs::read_dir(&user)?.count(), 0);
    Ok(())
}

// the notes come after the last block, in the three platforms, with and without the program for assistants: nothing but
// notes is left once the last `end block` has been said.
#[test]
fn the_notes_come_after_the_last_block() -> TestResult {
    for with_mcp in [true, false] {
        let rig = Rig::new(with_mcp)?;
        for platform in PLATFORMS {
            let out = rig.raw(platform, "bo", None)?;
            let lines: Vec<&str> = out.stdout.lines().collect();
            let last = lines
                .iter()
                .rposition(|line| *line == "end block")
                .ok_or("no block")?;
            let tail = lines.get(last + 1..).unwrap_or_default();
            assert!(!tail.is_empty(), "{platform}: no note after the last block");
            assert!(
                tail.iter().all(|line| line.starts_with("note: ")),
                "{platform}: {tail:?}"
            );
            let before = lines.get(..=last).unwrap_or_default();
            assert!(
                !before.iter().any(|line| line.starts_with("note: ")),
                "{platform}: a note comes before the last block"
            );
        }
    }
    Ok(())
}

// where each block goes is said with the words of the contract, letter by letter.
#[test]
fn where_each_block_goes_is_said_as_the_contract_says() -> TestResult {
    let rig = Rig::new(true)?;
    for (platform, name, place) in PLACES {
        let shown = rig.show(platform, "bo")?;
        assert_eq!(shown.block(name)?.place, place, "{platform} {name}");
    }
    Ok(())
}

// each platform says all of its notes, and only those, in their order; without the program for assistants the last one
// says so.
#[test]
fn each_platform_says_all_of_its_notes() -> TestResult {
    for with_mcp in [true, false] {
        let rig = Rig::new(with_mcp)?;
        for (platform, notes) in NOTES {
            let shown = rig.show(platform, "bo")?;
            let mut expected: Vec<&str> = notes.to_vec();
            if !with_mcp {
                expected.push(NO_MCP);
            }
            let got: Vec<&str> = shown.notes.iter().map(String::as_str).collect();
            assert_eq!(got, expected, "{platform} with_mcp={with_mcp}");
        }
    }
    Ok(())
}
