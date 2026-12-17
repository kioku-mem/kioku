//! The page of the hookup says what `kioku admin hookup` writes, with the same text: the constant of the opening that
//! failed, the notice for the person, the fallbacks, the command of the session and every note of the output.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{FALLBACK_MESSAGE, NO_ANSWER, Rig, commands};
use std::path::Path;

const PLATFORMS: [&str; 3] = ["claude-code", "antigravity", "opencode"];

fn page() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/hookup.md");
    Ok(std::fs::read_to_string(path)?
        .lines()
        .map(str::to_owned)
        .collect())
}

fn has_line(page: &[String], line: &str) -> bool {
    page.iter().any(|l| l == line)
}

// every note that the output has, with and without the program for assistants, is a line of the page of the hookup.
#[test]
fn every_note_of_the_output_is_in_the_page() -> TestResult {
    let page = page()?;
    for with_mcp in [true, false] {
        let rig = Rig::new(with_mcp)?;
        for platform in PLATFORMS {
            let shown = rig.show(platform, "bo")?;
            assert!(!shown.notes.is_empty(), "{platform}");
            for note in &shown.notes {
                assert!(
                    has_line(&page, &format!("note: {note}")),
                    "{platform}: the page of the hookup does not have the note: {note}"
                );
            }
        }
    }
    Ok(())
}

// the constant of the opening that failed and the notice are lines of the page, and the output writes the same ones.
#[test]
fn the_constant_and_the_notice_are_the_same_in_the_page_and_in_the_output() -> TestResult {
    let page = page()?;
    assert!(has_line(&page, NO_ANSWER));
    assert!(has_line(&page, FALLBACK_MESSAGE));
    let rig = Rig::new(false)?;
    let claude = rig
        .show("claude-code", "bo")?
        .block("settings")?
        .body
        .clone();
    assert!(claude.contains(NO_ANSWER) && claude.contains(FALLBACK_MESSAGE));
    let plugin = rig.show("opencode", "bo")?.block("plugin")?.body.clone();
    assert!(plugin.contains(&format!("const MISSING = \"{NO_ANSWER}\"")));
    Ok(())
}

// the fallbacks of Antigravity and the command of the session are written in the page as the output has them.
#[test]
fn the_fallbacks_and_the_command_of_the_session_are_in_the_page() -> TestResult {
    let page = page()?;
    let rig = Rig::new(false)?;
    let text = page.join("\n");
    let hooks = rig.show("antigravity", "bo")?.block("hooks")?.json()?;
    let mut seen = 0;
    for (command, _) in commands(&hooks) {
        let (_, fallback) = command.split_once(" || ").ok_or("a fallback")?;
        assert!(text.contains(fallback), "{fallback}");
        seen += 1;
    }
    assert_eq!(seen, 3);
    let settings = rig.show("claude-code", "bo")?.block("settings")?.json()?;
    let session = commands(&settings)
        .into_iter()
        .find(|(command, _)| command.contains("CLAUDE_ENV_FILE"))
        .map(|(command, _)| command)
        .ok_or("no command of the session")?;
    assert!(has_line(&page, &session));
    Ok(())
}

// each moment has a row in the tables of the page of the hookup with the timeout that the output sets.
#[test]
fn every_moment_has_its_timeout_in_a_table_of_the_page() -> TestResult {
    let page = page()?;
    let rig = Rig::new(false)?;
    for (platform, block) in [("claude-code", "settings"), ("antigravity", "hooks")] {
        let value = rig.show(platform, "bo")?.block(block)?.json()?;
        for (command, seconds) in commands(&value) {
            let Some((_, after)) = command.split_once(&format!(" hook {platform} ")) else {
                continue;
            };
            let moment = after.split_whitespace().next().ok_or("a moment")?;
            let found = page.iter().any(|line| {
                line.starts_with('|')
                    && line.contains(&format!("`{moment}`"))
                    && line.contains(&format!("| {seconds} |"))
            });
            assert!(found, "{platform} {moment} {seconds}");
        }
    }
    Ok(())
}
