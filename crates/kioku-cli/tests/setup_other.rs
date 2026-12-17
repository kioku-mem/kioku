//! `kioku setup --other` shows the lines that connect a tool Kioku does not know: the block of the server, with the whole
//! path of the `kioku-mcp` of the person who runs it, and the sentence for the instructions of the tool. It writes nothing.
//! Each test starts the executable from outside, with a throwaway home folder.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/setup.rs"]
mod setup;

use harness::TestResult;
use hookup::Installed;
use setup::Computer;

const BEFORE: &str = "To connect a tool that Kioku does not know, paste these lines where your tool keeps its MCP servers:

{
  \"mcpServers\": {
    \"kioku\": {
      \"command\": \"";

const AFTER: &str = "\",
      \"args\": [],
      \"env\": { \"KIOKU_AGENT\": \"assistant\" }
    }
  }
}

Then add this sentence to the instructions your tool always reads:

You have a memory called Kioku. Its tools come from the server kioku: call memory_brief at the start of a session,
memory_search before you build something, and memory_save when something is decided or learned.
";

// the block names the whole path of kioku-mcp, and no other line has a path; nothing is written.
#[test]
fn other_shows_the_lines_to_paste() -> TestResult {
    let computer = Computer::new(&[])?;
    let out = computer.run(&["setup", "--other"])?;
    let mcp = computer.installed.mcp().display().to_string();
    let wanted = format!("{BEFORE}{mcp}{AFTER}");
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (0, wanted.as_str()),
        "{out:?}"
    );
    let outside = out.stdout.replacen(&mcp, "", 1);
    assert!(
        !outside.contains('/') && !outside.contains('\\'),
        "{outside}"
    );
    let left: Vec<_> = std::fs::read_dir(computer.user())?.collect::<Result<_, _>>()?;
    assert!(left.is_empty(), "{left:?}");
    Ok(())
}

// without kioku-mcp next to the program there is no line to paste, and the refusal says how to put it there.
#[test]
fn other_without_the_server_is_refused() -> TestResult {
    let mut computer = Computer::new(&[])?;
    computer.installed = Installed::new(false)?;
    let out = computer.run(&["setup", "--other"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(
        out.stderr.contains("kioku-mcp is not next to kioku"),
        "{out:?}"
    );
    Ok(())
}
