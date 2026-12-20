//! The words of `kioku admin hookup <platform> --agent <name>`: a badly written command exits with 2 and the usage line;
//! a platform that does not exist exits with 1 with the names that do; an agent that is not registered exits with 1; and
//! `--agent` is an option of this command only. A refusal writes nothing and says nothing on the standard output.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::{Out, TestResult};
use hookup::Rig;

const USAGE: &str = "kioku: usage: kioku admin hookup <platform> --agent <name>";

/// Runs the hookup as the owner with `args` after `admin hookup`, and checks that it refused with `code`, that nothing was
/// said on the standard output and that nothing was written.
fn refused(rig: &Rig, code: i32, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    let before = rig.snapshot()?;
    let mut words = vec!["admin", "hookup"];
    words.extend_from_slice(args);
    let out = rig.call(&words).run()?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
    assert!(!out.stderr.is_empty(), "{args:?}: {out:?}");
    assert_eq!(rig.snapshot()?, before, "{args:?} wrote something");
    Ok(out)
}

fn first(out: &Out) -> &str {
    out.stderr.lines().next().unwrap_or_default()
}

/// Checks that the errors have no control byte and no letter outside ASCII.
fn plain(out: &Out) {
    assert!(
        out.stderr
            .bytes()
            .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
        "{:?}",
        out.stderr
    );
}

// a word too few, a word too many, an option that does not exist, an option without its value and an option twice are a
// command badly written: 2, and the usage line when the platform or the agent is missing.
#[test]
fn a_command_badly_written_exits_with_two() -> TestResult {
    let rig = Rig::new(false)?;
    for args in [&[][..], &["claude-code"], &["--agent", "bo"]] {
        assert_eq!(first(&refused(&rig, 2, args)?), USAGE, "{args:?}");
    }
    for args in [
        &["--agent"][..],
        &["claude-code", "--agent"],
        &["claude-code", "antigravity", "--agent", "bo"],
        &["claude-code", "--agent", "bo", "extra"],
        &["claude-code", "--agent", "bo", "--bogus"],
        &["claude-code", "--agent", "bo", "--agent", "ana"],
        &["claude-code", "--agent", "bo", "--all"],
        &["claude-code", "--agent", "bo", "-x"],
    ] {
        refused(&rig, 2, args)?;
    }
    let missing = refused(&rig, 2, &["claude-code", "--agent"])?;
    assert_eq!(
        first(&missing),
        "kioku: missing argument for option '--agent'"
    );
    assert!(missing.stderr.contains("--agent <value>"), "{missing:?}");
    Ok(())
}

// `--agent` belongs to this command: any other command does not know it, as before.
#[test]
fn the_option_agent_is_only_of_the_hookup() -> TestResult {
    let rig = Rig::new(false)?;
    for words in [
        &["brief", "--agent", "bo"][..],
        &["admin", "agent", "list", "--agent", "bo"],
        &["admin", "--agent", "bo", "hookup", "claude-code"],
        &["list", "--agent"],
        &["list", "hookup", "--agent", "bo"],
        &["foo", "hookup", "claude-code", "--agent", "bo"],
        &["hookup", "hookup", "claude-code", "--agent", "bo"],
    ] {
        let out = rig.call(words).run()?;
        assert_eq!(out.code, 2, "{words:?}: {out:?}");
        assert_eq!(first(&out), "kioku: unknown option --agent", "{words:?}");
    }
    let usage = rig.call(&["admin"]).run()?;
    assert_eq!(usage.code, 2, "{usage:?}");
    assert!(
        first(&usage).starts_with("kioku: usage: kioku admin init | doctor | ")
            && first(&usage).ends_with(" | hookup"),
        "{usage:?}"
    );
    Ok(())
}

// the option may come before the platform, and the platform may have any of the four names.
#[test]
fn the_option_comes_before_or_after_the_platform() -> TestResult {
    let rig = Rig::new(false)?;
    for platform in ["claude-code", "antigravity", "opencode", "codex"] {
        let after = rig
            .call(&["admin", "hookup", platform, "--agent", "bo"])
            .run()?;
        let before = rig
            .call(&["admin", "hookup", "--agent", "bo", platform])
            .run()?;
        let equals = rig
            .call(&["admin", "hookup", platform, "--agent=bo"])
            .run()?;
        assert_eq!(after.code, 0, "{after:?}");
        assert_eq!(before.stdout, after.stdout);
        assert_eq!(equals.stdout, after.stdout);
    }
    Ok(())
}

// a platform that does not exist is 1, with one line `kioku:` and the four names that do exist in lines `hint: `, and
// what a person typed is data: no other line, no control byte and no letter outside ASCII.
#[test]
fn a_platform_that_does_not_exist_is_refused_with_the_names_that_do() -> TestResult {
    let rig = Rig::new(false)?;
    for word in [
        "foo",
        "Claude-Code",
        "claude_code",
        "claudecode",
        "CLAUDE-CODE",
        "claude-code ",
        "",
        "a\nb",
        "\u{1b}[31mx",
        "x\ry",
        "\u{f1}",
        "claude-code\nhint: fake",
    ] {
        let out = refused(&rig, 1, &[word, "--agent", "bo"])?;
        let lines: Vec<&str> = out.stderr.lines().collect();
        assert_eq!(
            lines.iter().filter(|l| l.starts_with("kioku: ")).count(),
            1,
            "{out:?}"
        );
        assert!(
            first(&out).starts_with("kioku: unknown platform '"),
            "{out:?}"
        );
        let hints = lines.get(1..).unwrap_or_default();
        assert!(
            !hints.is_empty() && hints.iter().all(|l| l.starts_with("hint: ")),
            "{out:?}"
        );
        for name in ["claude-code", "antigravity", "opencode", "codex"] {
            assert!(hints.join("\n").contains(name), "{out:?}");
        }
        assert_eq!(
            hints,
            ["hint: the platforms are claude-code, antigravity, opencode, codex"],
            "{out:?}"
        );
        plain(&out);
    }
    let escaped = refused(&rig, 1, &["a\nb", "--agent", "bo"])?;
    assert_eq!(first(&escaped), "kioku: unknown platform 'a\\nb'");
    let letter = refused(&rig, 1, &["\u{f1}", "--agent", "bo"])?;
    assert_eq!(first(&letter), "kioku: unknown platform '\\u{f1}'");
    Ok(())
}

// the agent has to be registered: the refusal says its name as data, also when the program would not let such a name be
// registered.
#[test]
fn an_agent_that_is_not_registered_is_refused() -> TestResult {
    let rig = Rig::new(false)?;
    let none = refused(&rig, 1, &["claude-code", "--agent", "nobody"])?;
    assert_eq!(
        first(&none),
        "kioku: agent 'nobody' is not registered; ask the owner to add it"
    );
    for name in ["b o", "bo;ls", "b\no", "\u{f1}and\u{fa}", "..", "", "BO"] {
        let out = refused(&rig, 1, &["claude-code", "--agent", name])?;
        assert!(
            first(&out).starts_with("kioku: agent '")
                && first(&out).contains("' is not registered"),
            "{name:?}: {out:?}"
        );
        assert_eq!(
            out.stderr
                .lines()
                .filter(|l| l.starts_with("kioku: "))
                .count(),
            1
        );
        plain(&out);
    }
    Ok(())
}
