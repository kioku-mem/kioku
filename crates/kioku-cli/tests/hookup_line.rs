//! The hooks of Antigravity, which are a line for a shell, and the plugin of `OpenCode`, which starts the program without one.
//! A line is the program in double quotes and its words: who calls goes in `--agent` and the house in `--home`, in double
//! quotes, only when it is not the folder of the user. There is no variable in front and no fallback of `printf`. A path
//! with a space, a quote or a letter outside ASCII fits in the double quotes; what a shell reads inside them does not.
//! The plugin passes the same words to the program and sets no variable of Kioku for it.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{Rig, commands, copy_settled, sh};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The house of the rig, resolved, as the settings write it.
fn house_of(rig: &Rig) -> Result<String, Box<dyn std::error::Error>> {
    Ok(std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string())
}

/// The lines of the hooks of Antigravity, each with its timeout, in the order of their moments.
fn lines_of(value: &Value) -> Vec<(String, u64)> {
    let mut found = commands(value);
    found.sort();
    found
}

/// An input of Antigravity that every moment of its table reads.
fn input(dir: &Path) -> String {
    json!({
        "cwd": dir.display().to_string(), "conversationId": "conv-1", "hookEventName": "PreToolUse",
        "toolCall": { "id": "t1", "name": "run_command", "args": { "CommandLine": "ls" } },
    })
    .to_string()
}

/// A folder `name` beside the program, in mode 755, with the program and the program for assistants inside.
fn beside(rig: &Rig, name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = rig.installed.dir.join(name);
    std::fs::create_dir_all(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))?;
    for file in ["kioku", "kioku-mcp"] {
        copy_settled(&rig.installed.dir.join(file), &dir.join(file))?;
    }
    Ok(dir)
}

// each hook of Antigravity is the program in double quotes, `hook antigravity`, the moment and the two options, and nothing
// else: no variable in front, no `||` and no `printf`.
#[test]
fn every_line_of_antigravity_is_the_program_in_quotes_and_its_words() -> TestResult {
    let rig = Rig::new(false)?;
    let shown = rig.show("antigravity", "bo")?;
    let value = shown.block("hooks")?.json()?;
    let house = house_of(&rig)?;
    let line = |moment: &str, seconds: u64| {
        (
            format!(
                "\"{}\" hook antigravity {moment} --agent bo --home \"{house}\"",
                shown.exe
            ),
            seconds,
        )
    };
    let mut wanted = vec![
        line("session-start", 30),
        line("pre-invocation", 10),
        line("pre-tool-use", 10),
        line("stop", 10),
    ];
    wanted.sort();
    assert_eq!(lines_of(&value), wanted);
    let text = value.to_string();
    for banned in ["printf", "KIOKU_", "||"] {
        assert!(!text.contains(banned), "{banned}: {text}");
    }
    Ok(())
}

// when the house is the folder of the user the line does not name it.
#[test]
fn the_house_in_the_folder_of_the_user_is_not_written_in_a_line() -> TestResult {
    let rig = Rig::new(false)?;
    let house = rig.sandbox.house().display().to_string();
    let out = rig
        .call(&["admin", "hookup", "antigravity", "--agent", "bo"])
        .user_home(Some(&house))
        .run()?;
    let shown = hookup::parse(&out)?;
    let lines = lines_of(&shown.block("hooks")?.json()?);
    assert_eq!(lines.len(), 4);
    for (line, _) in &lines {
        assert!(line.ends_with(" --agent bo"), "{line}");
        assert!(!line.contains("--home"), "{line}");
    }
    Ok(())
}

// each line, run by `sh` with no variable at all, starts the program and answers an object of JSON with status 0.
#[test]
fn a_line_run_by_a_shell_answers_with_no_variable() -> TestResult {
    let rig = Rig::new(false)?;
    let shown = rig.show("antigravity", "bo")?;
    let dir = rig.sandbox.house();
    for (line, _) in lines_of(&shown.block("hooks")?.json()?) {
        let out = sh(&line, &dir, &[], input(&dir).as_bytes())?;
        assert_eq!(out.code, 0, "{line}: {out:?}");
        assert!(out.stderr.is_empty(), "{line}: {out:?}");
        let said: Value = serde_json::from_str(&out.stdout)?;
        assert!(said.is_object(), "{line}: {out:?}");
    }
    Ok(())
}

// a program and a house in folders with a space, a quote and a letter outside ASCII are written whole in the double quotes,
// and the line still starts the program.
#[test]
fn a_path_with_a_space_a_quote_or_a_letter_fits_in_the_quotes() -> TestResult {
    let rig = Rig::new(true)?;
    let dir = beside(&rig, "Ana Mar\u{ed}a's kioku")?;
    let house = rig.sandbox.root().join("the house of Ana Mar\u{ed}a");
    std::fs::create_dir_all(&house)?;
    let text = house.display().to_string();
    for words in [
        ["admin", "init", "--owner", "pat"].as_slice(),
        &["admin", "agent", "add", "bo"],
    ] {
        let made = rig.call(words).home_var(&text).run()?;
        assert_eq!(made.code, 0, "{made:?}");
    }
    let exe = dir.join("kioku").display().to_string();
    let out = hookup::Call::new(
        &rig.sandbox,
        &dir.join("kioku"),
        &["admin", "hookup", "antigravity", "--agent", "bo"],
    )
    .home_var(&text)
    .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    let shown = hookup::parse(&out)?;
    let lines = lines_of(&shown.block("hooks")?.json()?);
    assert_eq!(lines.len(), 4);
    for (line, _) in &lines {
        assert!(
            line.starts_with(&format!("\"{exe}\" hook antigravity ")),
            "{line}"
        );
        assert!(
            line.ends_with(&format!(" --agent bo --home \"{text}\"")),
            "{line}"
        );
        let ran = sh(line, &house, &[], input(&house).as_bytes())?;
        assert_eq!(ran.code, 0, "{line}: {ran:?}");
        assert!(
            serde_json::from_str::<Value>(&ran.stdout)?.is_object(),
            "{ran:?}"
        );
    }
    Ok(())
}

// what a shell reads inside double quotes (`"`, `$`, a backtick, `\`, and `%` for the shell of Windows) is refused in the
// path of the program, with status 1, nothing on the standard output and the name of what does not fit.
#[test]
fn what_a_shell_reads_inside_double_quotes_is_refused() -> TestResult {
    let rig = Rig::new(true)?;
    for name in [
        "with\"double",
        "with$dollar",
        "with`tick",
        "with\\back",
        "with%percent",
    ] {
        let dir = beside(&rig, name)?;
        let out = hookup::Call::new(
            &rig.sandbox,
            &dir.join("kioku"),
            &["admin", "hookup", "antigravity", "--agent", "bo"],
        )
        .run()?;
        assert_eq!(out.code, 1, "{name}: {out:?}");
        assert!(out.stdout.is_empty(), "{name}: {out:?}");
        let first = out.stderr.lines().next().unwrap_or_default();
        assert!(
            first.starts_with(
                "kioku: the executable path cannot be written in a settings line: it has a character that a shell reads inside double quotes"
            ),
            "{name}: {first}"
        );
        assert!(
            out.stderr
                .lines()
                .skip(1)
                .all(|line| line.starts_with("hint: ")),
            "{name}: {out:?}"
        );
    }
    Ok(())
}

// the plugin of OpenCode passes who calls and the house as words of the program and sets no variable of Kioku for it; the
// hook of its terminal still sets them, and the house only when it is written.
#[test]
fn the_plugin_passes_who_calls_in_its_words() -> TestResult {
    let rig = Rig::new(false)?;
    let text = rig.show("opencode", "bo")?.block("plugin")?.body.clone();
    assert!(
        text.contains("[\"hook\", \"opencode\", \"session-start\", \"--agent\", AGENT, ...(HOME_DIR === null ? [] : [\"--home\", HOME_DIR])]"),
        "{text}"
    );
    assert!(!text.contains("KIOKU_AGENT: AGENT"), "{text}");
    assert!(!text.contains("KIOKU_HOME: HOME_DIR"), "{text}");
    assert!(text.contains("env.KIOKU_AGENT = AGENT"), "{text}");
    let house = rig.sandbox.house().display().to_string();
    let out = rig
        .call(&["admin", "hookup", "opencode", "--agent", "bo"])
        .user_home(Some(&house))
        .run()?;
    let mine = hookup::parse(&out)?.block("plugin")?.body.clone();
    assert!(mine.contains("const HOME_DIR = null\n"), "{mine}");
    Ok(())
}
