//! `kioku admin install` does not write its set beside an install of its own that is still in a file as it wrote it, when what
//! it would write now is different (another program, another house): the file is refused with `kioku admin sync` as the way to
//! bring it up to date, and `--adopt` is not the way out. What install always did with its own install does not change. Each
//! test starts the executable from outside, with a throwaway `HOME` and programs that the test makes.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/undo.rs"]
mod undo;

use harness::{Out, TestResult};
use hookup::{Call, Installed};
use machine::{ALL, Machine, SETTINGS, text, world};
use serde_json::{Value, json};
use std::error::Error;
use undo::{commands, parsed, put_json, state};

/// The files that an install of the three tools writes in the home of the user, the one of Claude Code first.
const FILES: [&str; 5] = [
    SETTINGS,
    ".gemini/config/hooks.json",
    ".gemini/config/mcp_config.json",
    ".config/opencode/plugins/kioku/index.js",
    ".config/opencode/opencode.jsonc",
];

/// `install` for the agent `bo` by another copy of the program, which is in another folder.
fn moved(machine: &Machine, other: &Installed, extra: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut words = vec!["admin", "install", "--agent", "bo"];
    words.extend_from_slice(extra);
    Call::new(&machine.rig.sandbox, &other.exe(), &words)
        .path(&text(&machine.bin))
        .run()
}

/// A machine with the tools, the settings of a user and an install of its own.
fn installed(tools: &[&str]) -> Result<Machine, Box<dyn Error>> {
    let machine = Machine::new(tools)?;
    put_json(&machine.user().join(SETTINGS), &json!({"model": "x"}))?;
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(machine)
}

// A program that moved and an `install` said again, in place of `sync`, is refused with one tool and with three, with and
// without `--yes` and with `--adopt`: every file that has entries of the earlier install says how many there are (never what
// they hold) and names `kioku admin sync`, the hint is not `--adopt`, nothing is written and the house stays as it was.
#[test]
fn an_install_of_its_own_is_not_written_beside_by_a_moved_program() -> TestResult {
    for (tools, files) in [(&["claude"][..], 1), (ALL, FILES.len())] {
        let machine = installed(tools)?;
        let user = machine.user();
        let other = Installed::new(true)?;
        let before = world(&[&user])?;
        for extra in [&[][..], &["--yes"], &["--yes", "--adopt"]] {
            let out = moved(&machine, &other, extra)?;
            assert_eq!(out.code, 1, "{out:?}");
            assert!(out.stdout.is_empty(), "{out:?}");
            let said = out.stderr.lines().collect::<Vec<_>>();
            for file in FILES.iter().take(files) {
                let start = format!("{}/{file} has entries of an earlier install", text(&user));
                let line = said.iter().find(|line| line.contains(&start));
                let line = line.ok_or_else(|| format!("no cause for {file}: {out:?}"))?;
                assert!(line.contains("`kioku admin sync`"), "{line}");
            }
            assert!(!out.stderr.contains("--adopt"), "{out:?}");
            let old = text(&machine.rig.installed.dir);
            assert!(!out.all().contains(&old), "an entry was printed: {out:?}");
            assert_eq!(world(&[&user])?, before, "{extra:?}");
        }
        assert!(!user.join("started").exists(), "a tool was started");
    }
    Ok(())
}

// What `install` did with its own install does not change: the same command said again has nothing to do, an entry of its
// own that is missing is written again, and a tool that was left out by `--only` is added.
#[test]
fn what_install_did_with_its_own_install_does_not_change() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let first = machine.install(&["--agent", "bo", "--only", "claude-code", "--yes"])?;
    assert_eq!(first.code, 0, "{first:?}");
    let settled = world(&[&user])?;
    let again = machine.install(&["--agent", "bo", "--only", "claude-code", "--yes"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert_eq!(world(&[&user])?, settled);

    let mut settings = parsed(&user.join(SETTINGS))?;
    let stop = settings
        .pointer_mut("/hooks/Stop")
        .and_then(Value::as_array_mut)
        .ok_or("no list of Stop")?;
    let gone = stop.pop().ok_or("no entry")?;
    put_json(&user.join(SETTINGS), &settings)?;
    let out = machine.install(&["--agent", "bo", "--only", "claude-code", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let now = commands(&parsed(&user.join(SETTINGS))?);
    assert!(commands(&gone).iter().all(|command| now.contains(command)));

    let more = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(more.code, 0, "{more:?}");
    for file in FILES {
        assert!(user.join(file).exists(), "{file}");
    }
    assert!(state(&user).join("install.json").exists());
    assert!(!user.join("started").exists(), "a tool was started");
    Ok(())
}
