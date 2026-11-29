//! The form of what `kioku admin hookup` shows (the first line, the executable, the blocks and the notes), that the
//! executable is the one that runs and not one found in a search path, and that showing writes nothing.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{Rig, block_names};
use std::os::unix::fs::symlink;

const PLATFORMS: [&str; 3] = ["claude-code", "antigravity", "opencode"];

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

// the settings are JSON and the plugin is not: each block that is JSON is read as JSON.
#[test]
fn the_blocks_are_json_except_the_plugin() -> TestResult {
    let rig = Rig::new(true)?;
    for platform in PLATFORMS {
        let shown = rig.show(platform, "bo")?;
        for block in &shown.blocks {
            if block.name == "plugin" {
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
        let mcp = shown.block("mcp")?.json()?;
        let text = mcp.to_string();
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
    for name in [".claude", ".gemini", ".config", ".mcp.json", ".agents"] {
        assert!(!user.join(name).exists(), "{name}");
        assert!(!rig.sandbox.house().join(name).exists(), "{name}");
    }
    assert_eq!(std::fs::read_dir(&user)?.count(), 0);
    Ok(())
}
