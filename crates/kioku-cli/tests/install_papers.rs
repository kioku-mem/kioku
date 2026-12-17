//! `kioku admin install --yes` leaves the short paper of Kioku where Cursor, VS Code, Devin, Kiro and Pi load their rules,
//! each under the header that its tool needs to load it always, and `kioku admin uninstall --yes` takes the papers away. Pi
//! takes its addition to the prompt as a whole file: one that the user already has is not touched, and the run says so.
//! The test starts the executable from outside, with a throwaway `HOME` and programs that the test makes.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;

use harness::TestResult;
use machine::{Machine, put, text};

/// The programs that the five tools are found by.
const PROGRAMS: &[&str] = &["grok", "code", "devin", "kiro", "pi"];
/// The first line of the text of every paper of Kioku, after the header of its tool.
const MARKER: &str = "<!-- kioku-managed v1 -->\n# Kioku, the memory\n";

// each paper is in its place and starts with the header of its tool; the one of Pi has none. Uninstall takes them away.
#[test]
fn each_paper_has_the_header_of_its_tool() -> TestResult {
    let machine = Machine::new(PROGRAMS)?;
    let user = machine.user();
    let papers = [
        (".cursor/rules/kioku.mdc", "---\nalwaysApply: true\n---\n"),
        (
            ".copilot/instructions/kioku.instructions.md",
            "---\napplyTo: \"**\"\n---\n",
        ),
        (".devin/rules/kioku.md", "---\ntrigger: always_on\n---\n"),
        (".kiro/steering/kioku.md", "---\ninclusion: always\n---\n"),
        (".pi/agent/APPEND_SYSTEM.md", ""),
    ];
    // `grok` and `pi` alone are not the tools: their folders are.
    for folder in [".cursor", ".pi/agent"] {
        std::fs::create_dir_all(user.join(folder))?;
    }
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for (path, header) in papers {
        let paper = std::fs::read_to_string(user.join(path))?;
        assert!(
            paper.starts_with(&format!("{header}{MARKER}")),
            "{path}: {paper}"
        );
        assert!(paper.contains("You act in it as the agent `bo`."), "{path}");
    }
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for (path, _) in papers {
        assert!(!user.join(path).exists(), "{path}");
    }
    Ok(())
}

// an APPEND_SYSTEM.md that the user has stays byte for byte, the run says why there is no paper for Pi, and the server of Pi
// is still written.
#[test]
fn the_addition_of_pi_that_the_user_has_is_not_touched() -> TestResult {
    let machine = Machine::new(&["pi"])?;
    let user = machine.user();
    let own = user.join(".pi/agent/APPEND_SYSTEM.md");
    put(&own, b"Answer in one line.\n")?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(std::fs::read(&own)?, b"Answer in one line.\n");
    let note = format!(
        "note: {} is the user's, so the paper of Kioku is not written in it",
        text(&own)
    );
    assert!(out.stdout.lines().any(|line| line == note), "{out:?}");
    assert!(user.join(".pi/agent/mcp.json").exists());
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(std::fs::read(&own)?, b"Answer in one line.\n");
    Ok(())
}
