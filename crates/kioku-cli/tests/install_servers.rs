//! `kioku admin install --yes` in the tools that take the server for assistants in a file of JSON of their own: Claude
//! Desktop, Gemini CLI, Cursor, VS Code, Devin, Kiro and Pi. The server goes to `mcpServers.kioku` of each file and nothing
//! else in it changes, and `kioku admin uninstall --yes` gives back each file that was there, byte for byte, and takes away
//! the ones that it made. The test starts the executable from outside, with a throwaway `HOME` and programs that the test
//! makes, which leave a mark if they are ever started.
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
use std::path::{Path, PathBuf};

/// The programs that the tools are found by; Claude Desktop is found by its folder.
const PROGRAMS: &[&str] = &["gemini", "grok", "code", "devin", "kiro", "pi"];

/// The file of the servers of each tool, from the home of the user.
fn files(user: &Path) -> Vec<PathBuf> {
    let desktop = if cfg!(target_os = "macos") {
        "Library/Application Support/Claude"
    } else {
        ".config/Claude"
    };
    [
        format!("{desktop}/claude_desktop_config.json"),
        ".gemini/settings.json".to_owned(),
        ".cursor/mcp.json".to_owned(),
        ".copilot/mcp-config.json".to_owned(),
        ".config/devin/mcp_config.json".to_owned(),
        ".kiro/settings/mcp.json".to_owned(),
        ".pi/agent/mcp.json".to_owned(),
    ]
    .iter()
    .map(|file| user.join(file))
    .collect()
}

fn read(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

// each tool gets the server `kioku` in its file, beside what the file had; uninstall leaves the files that were there as
// they were, byte for byte, with their own indentation and without a line break at the end, and takes the others away.
#[test]
fn the_server_goes_into_each_file_and_uninstall_gives_each_file_back() -> TestResult {
    let machine = Machine::new(PROGRAMS)?;
    let user = machine.user();
    let files = files(&user);
    let had: [(&Path, &[u8]); 2] = [
        (
            &files[0],
            b"{\n    \"globalShortcut\": \"Ctrl+Space\",\n    \"mcpServers\": {\n        \"files\": {\n            \"command\": \"files-server\"\n        }\n    }\n}\n",
        ),
        (&files[1], b"{\"theme\": \"Default\"}"),
    ];
    for (path, bytes) in had {
        put(path, bytes)?;
    }
    // `grok` and `pi` alone are not the tools: their folders are.
    for folder in [".cursor", ".pi/agent"] {
        std::fs::create_dir_all(user.join(folder))?;
    }
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for file in &files {
        let server = read(file)?["mcpServers"]["kioku"].clone();
        assert!(
            server["command"]
                .as_str()
                .is_some_and(|command| command.ends_with("kioku-mcp")),
            "{}: {server}",
            file.display()
        );
        assert_eq!(server["env"]["KIOKU_AGENT"], json!("bo"));
    }
    assert_eq!(
        read(&files[0])?["mcpServers"]["files"]["command"],
        json!("files-server")
    );
    assert_eq!(read(&files[0])?["globalShortcut"], json!("Ctrl+Space"));
    assert_eq!(read(&files[1])?["theme"], json!("Default"));
    assert!(!user.join("started").exists());

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for (path, bytes) in had {
        assert_eq!(std::fs::read(path)?, bytes, "{}", path.display());
    }
    for file in files.iter().skip(had.len()) {
        assert!(!file.exists(), "{}", file.display());
    }
    Ok(())
}
