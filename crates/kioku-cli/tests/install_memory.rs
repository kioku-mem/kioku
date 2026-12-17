//! `kioku admin install --yes` turns off the memory that a tool has of its own, so that the agent keeps what it learns in one
//! memory: `autoMemoryEnabled` of Claude Code (on when it is not there), `experimental.autoMemory` of Gemini CLI, `memories`
//! of `[features]` of Codex and `enabled` of `[memory]` of the terminal of Cursor (each one only when it is on). `kioku admin
//! uninstall --yes` gives each one back, and leaves one that the user turned on again by hand, and says so.
//! The test starts the executable from outside, with a throwaway `HOME` and programs that the test makes.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;

use harness::TestResult;
use machine::{Machine, put};
use serde_json::{Value, json};
use std::path::Path;

const PROGRAMS: &[&str] = &["claude", "gemini", "codex", "grok"];

fn read(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

// each memory is off after the install, and each file is as it was after the uninstall.
#[test]
fn each_memory_is_turned_off_and_given_back() -> TestResult {
    let machine = Machine::new(PROGRAMS)?;
    let user = machine.user();
    let claude = user.join(".claude/settings.json");
    let gemini = user.join(".gemini/settings.json");
    let codex = user.join(".codex/config.toml");
    let grok = user.join(".grok/config.toml");
    let had: [(&Path, &[u8]); 4] = [
        (&claude, b"{\n  \"theme\": \"dark\"\n}\n"),
        (
            &gemini,
            b"{\n  \"experimental\": {\n    \"autoMemory\": true\n  }\n}\n",
        ),
        (&codex, b"model = \"o3\"\n\n[features]\nmemories = true\n"),
        (
            &grok,
            b"[memory]\nenabled = true # on\n\n[ui]\nenabled = true\n",
        ),
    ];
    for (path, bytes) in had {
        put(path, bytes)?;
    }
    // `grok` alone is not Cursor: its folder is.
    std::fs::create_dir_all(user.join(".cursor"))?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(read(&claude)?["autoMemoryEnabled"], json!(false));
    assert_eq!(read(&gemini)?["experimental"]["autoMemory"], json!(false));
    let text = std::fs::read_to_string(&codex)?;
    assert!(
        text.starts_with("model = \"o3\"\n\n[features]\nmemories = false\n"),
        "{text}"
    );
    assert_eq!(
        std::fs::read_to_string(&grok)?,
        "[memory]\nenabled = false # on\n\n[ui]\nenabled = true\n"
    );
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for (path, bytes) in had {
        assert_eq!(std::fs::read(path)?, bytes, "{}", path.display());
    }
    Ok(())
}

// a memory that is already off, or a terminal of Cursor without its file, gets nothing; one that the user turned on again
// after the install stays on after the uninstall, which says so and ends with 1.
#[test]
fn what_is_off_is_left_and_what_the_user_turned_on_stays() -> TestResult {
    let machine = Machine::new(PROGRAMS)?;
    let user = machine.user();
    let claude = user.join(".claude/settings.json");
    let gemini = user.join(".gemini/settings.json");
    let off = b"{\n  \"experimental\": {\n    \"autoMemory\": false\n  }\n}\n";
    put(&gemini, off)?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!user.join(".grok").exists());
    assert_eq!(read(&claude)?["autoMemoryEnabled"], json!(false));
    let mut settings = read(&claude)?;
    settings["autoMemoryEnabled"] = json!(true);
    put(&claude, serde_json::to_string_pretty(&settings)?.as_bytes())?;
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.contains("autoMemoryEnabled"), "{out:?}");
    assert_eq!(read(&claude)?["autoMemoryEnabled"], json!(true));
    assert_eq!(std::fs::read(&gemini)?, off);
    Ok(())
}
