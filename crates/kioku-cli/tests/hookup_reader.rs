//! Every command of a hook that the hookup shows goes through the reader of commands of the program and ends with 0, the
//! status with which a moment that exists does nothing of what follows; a command written wrong would end with 2, which a
//! platform may take for an order to stop (in `user-prompt-submit` the message of the person is refused, in
//! `post-tool-batch` the batch is cut, and in `stop` the agent is not let stop). That is why the hookup is shown and not
//! written by hand.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{Rig, commands};

/// The words of `kioku` that a command of a hook runs: after the executable, without the double quotes of a line.
fn words(command: &str) -> Option<Vec<String>> {
    let head = command.split(" || ").next()?;
    let (_, after) = head.split_once(" hook ")?;
    let mut all = vec!["hook".to_owned()];
    all.extend(
        after
            .split(' ')
            .map(|word| word.trim_matches('"').to_owned()),
    );
    Some(all)
}

// each command of the settings of Claude Code and of Antigravity is read by the program and ends with 0, with an empty
// input, in a house that answers and in one that does not.
#[test]
fn every_command_of_a_hook_is_read_and_ends_with_zero() -> TestResult {
    let rig = Rig::new(false)?;
    let mut run = 0;
    for (platform, block, count) in [("claude-code", "settings", 7), ("antigravity", "hooks", 3)] {
        let shown = rig.show(platform, "bo")?;
        let found = commands(&shown.block(block)?.json()?);
        let hooks: Vec<Vec<String>> = found.iter().filter_map(|(c, _)| words(c)).collect();
        assert_eq!(hooks.len(), count, "{platform}");
        for words in hooks {
            let args: Vec<&str> = words.iter().map(String::as_str).collect();
            assert_eq!(args.get(1), Some(&platform));
            let with_house = rig.call(&args).agent("bo").run()?;
            assert_eq!(with_house.code, 0, "{args:?}: {with_house:?}");
            let without = rig
                .call(&args)
                .agent("bo")
                .no_home()
                .dir(&rig.sandbox.outside())
                .run()?;
            assert_eq!(without.code, 0, "{args:?}: {without:?}");
            run += 1;
        }
    }
    assert_eq!(run, 10);
    Ok(())
}

// the plugin runs one command for each moment, with who calls in its words, and each is also read by the program.
#[test]
fn the_command_of_the_plugin_is_read_and_ends_with_zero() -> TestResult {
    let rig = Rig::new(false)?;
    let shown = rig.show("opencode", "bo")?;
    let plugin = &shown.block("plugin")?.body;
    assert!(
        plugin.contains("[\"hook\", \"opencode\", moment, \"--agent\", AGENT"),
        "{plugin}"
    );
    for moment in [
        "session-start",
        "session-compact",
        "session-end",
        "reminder",
    ] {
        assert!(plugin.contains(&format!("ask(\"{moment}\"")), "{moment}");
        let out = rig
            .call(&["hook", "opencode", moment, "--agent", "bo"])
            .run()?;
        assert_eq!(out.code, 0, "{moment}: {out:?}");
    }
    Ok(())
}
