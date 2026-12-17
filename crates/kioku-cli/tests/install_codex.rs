//! `kioku admin install --yes` puts the server for assistants of Codex in a block of its own at the end of `config.toml`,
//! between two lines that mark it, and `kioku admin uninstall --yes` takes the block away. The rest of the file is never
//! read as TOML nor written again: a file that Kioku does not understand stops the run, and a block that the user edited stays.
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

/// The settings of the user, without a line break at the end.
const HAD: &[u8] = b"model = \"o3\"\n\n[projects.\"/work\"]\ntrust_level = \"trusted\"";
const BEGIN: &str = "# kioku-managed begin\n[mcp_servers.kioku]\ncommand = \"";
const END: &str = "# kioku-managed end\n";

// the block goes after what the file had, on a line of its own, with the program, the agent and nothing else; uninstall gives
// the file back byte for byte.
#[test]
fn the_block_goes_at_the_end_and_uninstall_gives_the_file_back() -> TestResult {
    let machine = Machine::new(&["codex"])?;
    let config = machine.user().join(".codex/config.toml");
    put(&config, HAD)?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let text = std::fs::read_to_string(&config)?;
    let mut ours = String::from_utf8(HAD.to_vec())?;
    ours.push('\n');
    let block = text
        .strip_prefix(&ours)
        .ok_or("the file lost what it had")?;
    assert!(block.starts_with(BEGIN), "{text}");
    assert!(block.ends_with(END), "{text}");
    assert!(block.contains("kioku-mcp\"\n"), "{text}");
    assert!(block.contains("\n[mcp_servers.kioku.env]\n"), "{text}");
    assert!(block.contains("\nKIOKU_AGENT = \"bo\"\n"), "{text}");
    let again = machine.install(&["--agent", "bo"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("| unchanged"), "{again:?}");
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(std::fs::read(&config)?, HAD);
    Ok(())
}

// what the user added after the install stays and only the block goes; a block that the user edited stays, and the run says so.
#[test]
fn uninstall_takes_only_the_block_that_is_still_as_it_was_written() -> TestResult {
    let machine = Machine::new(&["codex"])?;
    let config = machine.user().join(".codex/config.toml");
    put(&config, HAD)?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let mut text = std::fs::read_to_string(&config)?;
    text.push_str("approval_policy = \"never\"\n");
    put(&config, text.as_bytes())?;
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let left = std::fs::read_to_string(&config)?;
    assert!(!left.contains("kioku"), "{left}");
    assert!(left.starts_with("model = \"o3\"\n"), "{left}");
    assert!(left.ends_with("approval_policy = \"never\"\n"), "{left}");

    put(&config, HAD)?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let edited =
        std::fs::read_to_string(&config)?.replace("KIOKU_AGENT = \"bo\"", "KIOKU_AGENT = \"al\"");
    put(&config, edited.as_bytes())?;
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.contains("mcp_servers.kioku"), "{out:?}");
    assert_eq!(std::fs::read_to_string(&config)?, edited);
    Ok(())
}

// a file that Kioku cannot read without the rules of TOML stops the run, and nothing is written.
#[test]
fn a_file_that_kioku_does_not_understand_stops_the_run() -> TestResult {
    let tricky: [&[u8]; 3] = [
        b"notes = '''\n# kioku-managed begin\n",
        b"[mcp_servers.kioku]\ncommand = \"other\"\n",
        b"# kioku-managed begin\n# kioku-managed begin\n# kioku-managed end\n",
    ];
    for had in tricky {
        let machine = Machine::new(&["codex"])?;
        let config = machine.user().join(".codex/config.toml");
        put(&config, had)?;
        let out = machine.install(&["--agent", "bo", "--yes"])?;
        assert_ne!(out.code, 0, "{out:?}");
        assert!(out.stderr.contains("config.toml"), "{out:?}");
        assert_eq!(std::fs::read(&config)?, had);
    }
    Ok(())
}
