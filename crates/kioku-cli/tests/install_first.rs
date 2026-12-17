//! The first version of Kioku started its hooks with a script called `kioku.sh`. `kioku admin install` refuses to put its own
//! beside them: it says how many there are and in which file, never what they say, changes nothing of the other memory, and
//! `--adopt` does not get past it. Each test starts the executable from outside, with a throwaway `HOME` and programs that
//! the test makes, which leave a mark if they are ever started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/undo.rs"]
mod undo;

use harness::TestResult;
use machine::{ALL, Machine, SETTINGS, text, world};
use serde_json::{Value, json};
use undo::{commands, parsed, put_json, state};

const HOOKS: &str = ".gemini/config/hooks.json";
const OPENCODE: &str = ".config/opencode/opencode.json";
const OLD: &str = "hooks of the first version of Kioku (commands that start kioku.sh)";

fn group(command: &str) -> Value {
    json!({"hooks": [{"type": "command", "command": command}]})
}

// Hooks of the first version stop the run with or without `--yes` and with or without `--adopt`: the output says how many
// there are in each file, that the owner takes them out by hand, and nothing that they say. Nothing is written, not in the
// files that are fine and not in the entries of another memory; what the plan says of another memory when a tool that is not
// stopped is asked for leaves its file as it was.
#[test]
fn a_hook_of_the_first_version_stops_the_run_and_nothing_is_written() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let secret = format!("{}-{}", "sk", "fake-9f8e7d6c5b4a39281706");
    let first = group(&format!("TOKEN={secret} /old/memory/kioku.sh stop"));
    let second = group("/old/kioku.sh end");
    let user_hooks = json!({"Stop": [first, second], "Start": [group("echo done")]});
    put_json(
        &user.join(SETTINGS),
        &json!({"model": "x", "hooks": user_hooks}),
    )?;
    let old = json!({"x": {"Pre": [{"command": "kioku.sh start"}]}});
    put_json(&user.join(HOOKS), &old)?;
    let other = json!({"mcp": {"servers": {"engram": {"command": ["engram", "--key", secret]}}}});
    put_json(&user.join(OPENCODE), &other)?;
    let before = world(&[&user])?;
    let (settings, hooks) = (text(&user.join(SETTINGS)), text(&user.join(HOOKS)));
    let arguments: [&[&str]; 4] = [
        &["--agent", "bo"],
        &["--agent", "bo", "--yes"],
        &["--agent", "bo", "--adopt"],
        &["--agent", "bo", "--adopt", "--yes"],
    ];
    for args in arguments {
        let out = machine.install(args)?;
        assert_eq!(out.code, 1, "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        let said = format!("kioku: {settings} has {OLD}: 2 found");
        assert!(out.stderr.starts_with(&said), "{args:?}: {out:?}");
        let also = format!("hint: also {hooks} has {OLD}: 1 found");
        assert!(out.stderr.contains(&also), "{args:?}: {out:?}");
        let by_hand = "hint: the owner takes them out by hand; the installer never changes them and --adopt does not replace them";
        assert!(out.stderr.contains(by_hand), "{args:?}: {out:?}");
        assert!(!out.all().contains(&secret), "{args:?}: {out:?}");
        assert!(!out.all().contains("/old/"), "{args:?}: {out:?}");
        assert_eq!(world(&[&user])?, before, "{args:?}");
    }
    assert!(!state(&user).exists());
    assert!(!user.join("started").exists(), "a tool was started");
    let out = machine.install(&["--agent", "bo", "--only", "opencode"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let note = format!(
        "note: another memory is set up in {}: engram",
        text(&user.join(OPENCODE))
    );
    assert!(out.stdout.lines().any(|line| line == note), "{out:?}");
    assert_eq!(world(&[&user])?, before);
    Ok(())
}

// A hook of the first version is a hook command whose program is called `kioku.sh`, in any folder, with variables before it
// or without. A command that only has the name in its text (a word of an `echo`, a comment, a file name that goes on), and a
// command that is not a hook, are not.
#[test]
fn only_a_hook_command_that_starts_the_script_counts() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let counts = [
        "kioku.sh stop",
        "/old/kioku.sh start",
        "A=1 B=2 /srv/old/kioku.sh stop",
        "'/old/kioku.sh' end",
    ];
    let not = [
        "echo kioku.sh",
        "echo /old/kioku.sh start",
        "# /old/kioku.sh stop",
        "tail -f /var/log/kioku.sh.log",
        "/old/kioku.sh.bak stop",
        "/old/mykioku.sh stop",
    ];
    let line = json!({"type": "command", "command": "/old/kioku.sh"});
    let stray = |commands: &[&str]| {
        let groups: Vec<Value> = commands.iter().map(|command| group(command)).collect();
        json!({"statusLine": line, "hooks": {"Stop": groups}})
    };
    let mixed: Vec<&str> = counts.iter().chain(&not).copied().collect();
    let path = user.join(SETTINGS);

    put_json(&path, &stray(&mixed))?;
    let before = world(&[&user])?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let said = format!("kioku: {} has {OLD}: 4 found", text(&path));
    assert!(out.stderr.starts_with(&said), "{out:?}");
    assert_eq!(world(&[&user])?, before);

    machine.reset(&["claude"])?;
    put_json(&path, &stray(&not))?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let after = commands(&parsed(&path)?);
    for command in not.iter().chain(&["/old/kioku.sh"]) {
        assert!(after.iter().any(|found| found == command), "{command}");
    }
    Ok(())
}
