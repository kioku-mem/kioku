//! The page of the hookup says what `kioku admin hookup` writes, with the same text: the constant of the opening that
//! failed, the form of a line of Antigravity, the timeout of every moment and every note of the output.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{NO_ANSWER, Rig, commands};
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

// the constant of the opening that failed is a line of the page, and the plugin writes the same one.
#[test]
fn the_constant_is_the_same_in_the_page_and_in_the_output() -> TestResult {
    let page = page()?;
    assert!(has_line(&page, NO_ANSWER));
    let rig = Rig::new(false)?;
    let plugin = rig.show("opencode", "bo")?.block("plugin")?.body.clone();
    assert!(plugin.contains(&format!("const MISSING = \"{NO_ANSWER}\"")));
    Ok(())
}

// the lines of Antigravity have the form that the page writes, and no fallback after it.
#[test]
fn the_lines_of_antigravity_have_the_form_of_the_page() -> TestResult {
    let page = page()?;
    let rig = Rig::new(false)?;
    let text = page.join("\n");
    assert!(
        text.contains(
            "`\"<executable>\" hook antigravity <moment> --agent <name> --home \"<house>\"`"
        ),
        "the form of the line is not in the page"
    );
    let shown = rig.show("antigravity", "bo")?;
    let hooks = shown.block("hooks")?.json()?;
    let mut seen = 0;
    for (command, _) in commands(&hooks) {
        assert!(
            command.starts_with(&format!("\"{}\" hook antigravity ", shown.exe)),
            "{command}"
        );
        assert!(!command.contains(" || "), "{command}");
        seen += 1;
    }
    assert_eq!(seen, 4);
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
