//! The whole round trip of the installer on a machine with the three tools: `kioku admin install --yes` from a home with no
//! house opens the house and puts everything the design says (the hooks, the server, the short paper of each tool), and
//! `kioku admin uninstall --yes` takes all of it away. What the user had comes back byte for byte, and of Kioku only the
//! memory and the copies stay, as the design says. The test starts the executable from outside, with a throwaway `HOME`
//! and three tools that the test makes: `agy` and `opencode` leave a mark if they are ever started, and `claude` keeps the
//! server that it is told to add in a file outside the home, as Claude Code does in its own state.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/undo.rs"]
mod undo;

use harness::{Out, Sandbox, TestResult};
use hookup::{Call, Installed, parse};
use machine::{put, stub, text, world};
use serde_json::Value;
use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use undo::{parsed, without_state};

/// A `claude` that does what Claude Code does with a server of the user, keeping it in the file `STATE`; any other command
/// leaves a mark in the home of the user.
const CLAUDE: &str = "#!/bin/sh
state='STATE'
case \"$1 $2\" in
'mcp add-json')
  if [ -e \"$state\" ]; then echo 'MCP server kioku already exists in user config'; exit 1; fi
  printf '%s' \"$4\" > \"$state\"
  echo 'Added stdio MCP server kioku to user config' ;;
'mcp get')
  if [ ! -e \"$state\" ]; then echo 'No MCP server named \"kioku\".'; exit 1; fi ;;
'mcp remove')
  if [ ! -e \"$state\" ]; then echo 'No MCP server named \"kioku\" in user scope'; exit 1; fi
  /bin/rm \"$state\" || exit 1
  echo 'Removed MCP server kioku from user config' ;;
*)
  echo started > \"$HOME/started\" ;;
esac
";

/// The line that every whole file of Kioku starts with.
const MARK: &str = "<!-- kioku-managed v1 -->";

/// The settings of the three tools as a user has them before Kioku: their keys, their hooks and servers, a value that has
/// the form of a key, no final line break, a mode that is not the usual one and a paper of their own.
fn populate(user: &Path) -> TestResult {
    let settings = user.join(".claude/settings.json");
    put(
        &settings,
        b"{\n\t\"model\": \"x\",\n\t\"env\": {\"API_TOKEN\": \"sk-fake-1a2b3c4d5e6f7a8b\"},\n\t\"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo done\"}]}]}\n}",
    )?;
    std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o640))?;
    put(&user.join(".claude/rules/mine.md"), b"# Mine\n")?;
    put(
        &user.join(".gemini/config/hooks.json"),
        b"{\n    \"mine\": {\"SessionStart\": [{\"type\": \"command\", \"command\": \"echo hi\"}]}\n}\n",
    )?;
    put(
        &user.join(".gemini/config/mcp_config.json"),
        b"{\"mcpServers\":{\"mine\":{\"command\":\"x\"}}}",
    )?;
    put(
        &user.join(".config/opencode/opencode.json"),
        b"{\r\n  \"theme\": \"dark\",\r\n  \"instructions\": [\"mine.md\"]\r\n}\r\n",
    )
}

/// A home with the settings of the user, the program in a folder that can be trusted, the three tools and no house.
struct World {
    sandbox: Sandbox,
    installed: Installed,
    bin: PathBuf,
    server: PathBuf,
}

impl World {
    fn new() -> Result<Self, Box<dyn Error>> {
        let sandbox = Sandbox::new()?;
        let installed = Installed::new(true)?;
        let bin = sandbox.root().join("bin");
        let server = sandbox.root().join("claude-server.json");
        for tool in ["agy", "opencode"] {
            stub(&bin.join(tool))?;
        }
        stub(&bin.join("claude"))?;
        put(
            &bin.join("claude"),
            CLAUDE.replace("STATE", &text(&server)).as_bytes(),
        )?;
        populate(&sandbox.user_home())?;
        Ok(Self {
            sandbox,
            installed,
            bin,
            server,
        })
    }

    fn user(&self) -> PathBuf {
        self.sandbox.user_home()
    }

    /// `kioku admin <args>` from a folder outside the house, with no `KIOKU_HOME`, as somebody who installs runs it.
    fn admin(&self, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        let mut words = vec!["admin"];
        words.extend_from_slice(args);
        Call::new(&self.sandbox, &self.installed.exe(), &words)
            .no_home()
            .dir(&self.sandbox.outside())
            .path(&text(&self.bin))
            .run()
    }

    /// `kioku <args>` as the owner, inside the house.
    fn in_house(&self, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        Call::new(&self.sandbox, &self.installed.exe(), args).run()
    }

    /// A block of `kioku admin hookup <platform> --agent bo`, read as JSON or as text.
    fn block(&self, platform: &str, name: &str) -> Result<(Value, String), Box<dyn Error>> {
        let out = self.in_house(&["admin", "hookup", platform, "--agent", "bo"])?;
        let shown = parse(&out)?;
        let block = shown.block(name)?;
        let json = block.json().unwrap_or(Value::Null);
        Ok((json, block.body.clone()))
    }
}

fn at<'a>(value: &'a Value, keys: &[&str]) -> Result<&'a Value, Box<dyn Error>> {
    keys.iter()
        .try_fold(value, |found, key| found.get(*key))
        .ok_or_else(|| format!("nothing at {keys:?} in {value}").into())
}

fn starts(path: &Path, head: &str) -> TestResult {
    let content = std::fs::read_to_string(path)?;
    assert!(content.starts_with(head), "{}: {content}", path.display());
    Ok(())
}

/// Every group of hooks of `wanted` is in the same event of `found`.
fn has_hooks(found: &Value, wanted: &Value) -> TestResult {
    for (event, groups) in wanted.as_object().ok_or("hooks that are not an object")? {
        let there = found
            .get(event)
            .and_then(Value::as_array)
            .ok_or(event.clone())?;
        for group in groups.as_array().ok_or("an event that is not a list")? {
            assert!(there.contains(group), "{event}: {group} is not in {found}");
        }
    }
    Ok(())
}

/// What the design says that an install writes is there: the house with the agent, and for each tool its hooks, its server
/// and its short paper.
fn everything_is_there(machine: &World) -> TestResult {
    let (user, house) = (machine.user(), machine.sandbox.house());
    assert!(house.join(".kioku").is_dir());
    let agents = machine.in_house(&["admin", "agent", "list"])?;
    assert!(agents.stdout.contains("bo | agent"), "{agents:?}");

    let claude = user.join(".claude");
    let settings = parsed(&claude.join("settings.json"))?;
    has_hooks(
        at(&settings, &["hooks"])?,
        at(&machine.block("claude-code", "settings")?.0, &["hooks"])?,
    )?;
    assert_eq!(at(&settings, &["env", "KIOKU_AGENT"])?, "bo");
    assert_eq!(
        at(&settings, &["env", "KIOKU_HOME"])?,
        &Value::from(text(&house))
    );
    let server = parsed(&machine.server)?;
    assert_eq!(
        at(&server, &["command"])?,
        &Value::from(text(&machine.installed.mcp()))
    );
    starts(&claude.join("rules/kioku.md"), MARK)?;

    let gemini = user.join(".gemini/config");
    let hooks = machine.block("antigravity", "hooks")?.0;
    assert_eq!(
        at(&parsed(&gemini.join("hooks.json"))?, &["kioku"])?,
        at(&hooks, &["kioku"])?
    );
    let mcp = machine.block("antigravity", "mcp")?.0;
    let servers = parsed(&gemini.join("mcp_config.json"))?;
    assert_eq!(
        at(&servers, &["mcpServers", "kioku"])?,
        at(&mcp, &["mcpServers", "kioku"])?
    );
    starts(
        &gemini.join("rules/kioku.md"),
        &format!("---\ntrigger: always_on\n---\n{MARK}"),
    )?;

    let opencode = user.join(".config/opencode");
    let plugin = machine.block("opencode", "plugin")?.1;
    assert_eq!(
        std::fs::read_to_string(opencode.join("plugins/kioku/index.js"))?,
        plugin
    );
    let config = parsed(&opencode.join("opencode.json"))?;
    let mcp = machine.block("opencode", "mcp")?.0;
    assert_eq!(
        at(&config, &["mcp", "servers", "kioku"])?,
        at(&mcp, &["mcp", "servers", "kioku"])?
    );
    let rules = opencode.join("kioku-rules.md");
    let listed = at(&config, &["instructions"])?
        .as_array()
        .ok_or("no list")?;
    assert!(listed.contains(&Value::from(text(&rules))), "{config}");
    starts(&rules, MARK)?;
    Ok(())
}

/// The whole tree of the home of the user, in the order of its paths.
fn home_tree(user: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut lines = world(&[user])?;
    lines.sort_unstable();
    Ok(lines)
}

/// The folder that the `rm -r '<folder>'` of the line that starts with `start` takes away.
fn to_delete(out: &Out, start: &str) -> Result<PathBuf, Box<dyn Error>> {
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with(start))
        .ok_or_else(|| format!("no line {start}: {out:?}"))?;
    let (_, command) = line
        .split_once("rm -r '")
        .ok_or(format!("no command in {line}"))?;
    let (folder, _) = command
        .split_once('\'')
        .ok_or(format!("a command that does not end: {line}"))?;
    Ok(PathBuf::from(folder))
}

// install puts everything the design says and uninstall takes all of it away: the files of the user are as they were, byte
// for byte and with their modes, Claude Code no longer has the server and no tool other than Claude Code was started. Of
// Kioku only the memory and the copies stay; the memory is in the house, and once the owner runs the command of the line of
// the copies, the home of the user is exactly as it was before the install.
#[test]
fn install_puts_everything_and_uninstall_takes_everything_away() -> TestResult {
    let machine = World::new()?;
    let user = machine.user();
    let house = text(&machine.sandbox.house());
    let before = home_tree(&user)?;

    let out = machine.admin(&[
        "install", "--home", &house, "--owner", "pat", "--agent", "bo", "--yes",
    ])?;
    assert_eq!(out.code, 0, "{out:?}");
    everything_is_there(&machine)?;

    let state = user.join(".config/kioku");
    let out = machine.admin(&["uninstall", "--only", "opencode", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        to_delete(&out, "copies | ")?,
        state.join("backups"),
        "{out:?}"
    );
    let out = machine.admin(&["uninstall", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(to_delete(&out, "copies | ")?, state, "{out:?}");
    assert_eq!(
        without_state(home_tree(&user)?, &user),
        without_state(before.clone(), &user)
    );
    assert!(!machine.server.exists(), "Claude Code still has the server");
    assert!(!user.join("started").exists(), "a tool was started");
    assert_eq!(
        to_delete(&out, "memory | ")?,
        machine.sandbox.house().join(".kioku")
    );
    assert!(machine.sandbox.house().join(".kioku").is_dir());
    std::fs::remove_dir_all(to_delete(&out, "copies | ")?)?;
    assert_eq!(home_tree(&user)?, before, "{out:?}");
    Ok(())
}
