//! What the hookup trusts and what fits in a line of settings: the executable, the program for assistants and every folder
//! up to `/` have to belong to the user or to root and be written by nobody else (a folder of root with the sticky bit is
//! fine, one of the user is not); a link is judged by where it leads; and the paths that go in a line of a shell (the
//! hooks of Antigravity) go between double quotes without a sign that a shell reads there, while a hook that is a
//! program and its words takes any path.
//! A refusal is 1, says nothing on the standard output and writes nothing.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::{Out, TestResult};
use hookup::{BUILD_FIRST, Rig};

/// Why a path does not fit between the double quotes of a line of settings.
const NOT_QUOTED: &str = "it has a character that a shell reads inside double quotes: \" $ ` \\ % or a control character";
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

fn chmod(path: &Path, mode: u32) -> TestResult {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

/// A folder `base/<name>` with the program (and the program for assistants) inside, in mode 755.
fn put(rig: &Rig, name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = rig.installed.dir.join(name);
    std::fs::create_dir_all(&dir)?;
    chmod(&dir, 0o755)?;
    for file in ["kioku", "kioku-mcp"] {
        let to = dir.join(file);
        hookup::copy_settled(&rig.installed.dir.join(file), &to)?;
    }
    Ok(dir)
}

/// Runs the hookup of `claude-code` for `bo` with the program at `exe`, as the owner.
fn run_at(rig: &Rig, exe: &Path) -> Result<Out, Box<dyn std::error::Error>> {
    run_on(rig, exe, "claude-code")
}

/// Runs the hookup of `platform` for `bo` with the program at `exe`, as the owner.
fn run_on(rig: &Rig, exe: &Path, platform: &str) -> Result<Out, Box<dyn std::error::Error>> {
    hookup::Call::new(
        &rig.sandbox,
        exe,
        &["admin", "hookup", platform, "--agent", "bo"],
    )
    .run()
}

/// Checks a refusal of 1 with the form of the program that cannot be hooked up: the first line names `path` and says
/// `word`, there are lines `hint: `, nothing was said on the standard output and nothing was written.
fn untrusted(rig: &Rig, exe: &Path, path: &Path, word: &str) -> TestResult {
    let before = rig.snapshot()?;
    let out = run_at(rig, exe)?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let first = out.stderr.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("kioku: the executable cannot be hooked up: "),
        "{first}"
    );
    assert!(
        first.ends_with(" is writable by other users")
            || first.ends_with(" is not owned by you or root"),
        "{first}"
    );
    assert!(
        first.contains(&path.display().to_string()),
        "{first} should name {}",
        path.display()
    );
    assert!(first.contains(word), "{first}");
    let hints: Vec<&str> = out.stderr.lines().skip(1).collect();
    assert!(
        !hints.is_empty() && hints.iter().all(|l| l.starts_with("hint: ")),
        "{out:?}"
    );
    assert_eq!(rig.snapshot()?, before);
    Ok(())
}

// a program that nobody else can write, in folders that nobody else writes up to `/` (the folder for temporary files, which
// is of root and sticky, included), is shown.
#[test]
fn a_program_nobody_else_writes_is_shown() -> TestResult {
    let rig = Rig::new(true)?;
    let dir = put(&rig, "good")?;
    let shown = hookup::parse(&run_at(&rig, &dir.join("kioku"))?)?;
    assert_eq!(shown.exe, dir.join("kioku").display().to_string());
    Ok(())
}

// the executable written by the group or by everybody else is refused.
#[test]
fn an_executable_written_by_the_group_or_by_others_is_refused() -> TestResult {
    let rig = Rig::new(true)?;
    for (name, mode) in [
        ("group", 0o775),
        ("others", 0o757),
        ("both", 0o777),
        ("group-file", 0o764),
    ] {
        let dir = put(&rig, name)?;
        chmod(&dir.join("kioku"), mode)?;
        untrusted(&rig, &dir.join("kioku"), &dir.join("kioku"), "writable")?;
    }
    Ok(())
}

// a folder of the path written by the group or by others is refused at any height, and the refusal names that folder.
#[test]
fn a_folder_of_the_path_written_by_others_is_refused_at_any_height() -> TestResult {
    let rig = Rig::new(true)?;
    let top = put(&rig, "high")?;
    let low = top.join("sub");
    std::fs::create_dir_all(&low)?;
    chmod(&low, 0o755)?;
    for file in ["kioku", "kioku-mcp"] {
        hookup::copy_settled(&top.join(file), &low.join(file))?;
    }
    for mode in [0o775, 0o757, 0o777] {
        chmod(&top, mode)?;
        untrusted(&rig, &low.join("kioku"), &top, "writable")?;
        chmod(&top, 0o755)?;
        chmod(&low, mode)?;
        untrusted(&rig, &low.join("kioku"), &low, "writable")?;
        chmod(&low, 0o755)?;
    }
    let out = run_at(&rig, &low.join("kioku"))?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

// the sticky bit of a folder of the user does not save it: only the one of root does (that one is fixed by the unit test of `judge`, which does not need a folder of root).
#[test]
fn the_sticky_bit_of_a_folder_of_the_user_does_not_save_it() -> TestResult {
    let rig = Rig::new(true)?;
    let dir = put(&rig, "sticky")?;
    chmod(&dir, 0o1777)?;
    untrusted(&rig, &dir.join("kioku"), &dir, "writable")?;
    chmod(&dir, 0o1755)?;
    assert_eq!(run_at(&rig, &dir.join("kioku"))?.code, 0);
    Ok(())
}

// a link is judged by where it leads: the program that is written by others behind a link is refused, and the refusal
// names the folder of the destination and not the link.
#[test]
fn a_link_is_judged_by_where_it_leads() -> TestResult {
    let rig = Rig::new(true)?;
    let real = put(&rig, "real")?;
    let via = rig.installed.dir.join("via");
    std::fs::create_dir_all(&via)?;
    chmod(&via, 0o755)?;
    symlink(real.join("kioku"), via.join("kioku"))?;
    assert_eq!(run_at(&rig, &via.join("kioku"))?.code, 0);
    chmod(&real, 0o757)?;
    untrusted(&rig, &via.join("kioku"), &real, "writable")?;
    let out = run_at(&rig, &via.join("kioku"))?;
    assert!(
        !out.stderr
            .lines()
            .next()
            .unwrap_or_default()
            .contains("via"),
        "{out:?}"
    );
    Ok(())
}

// the program for assistants has to be trusted too: written by the group or by others, it is refused, and when it is a
// link to a file in a folder that others write the refusal names that folder.
#[test]
fn the_program_for_assistants_has_to_be_trusted_too() -> TestResult {
    let rig = Rig::new(true)?;
    for (name, mode) in [("mcp-group", 0o775), ("mcp-others", 0o757)] {
        let dir = put(&rig, name)?;
        chmod(&dir.join("kioku-mcp"), mode)?;
        untrusted(&rig, &dir.join("kioku"), &dir.join("kioku-mcp"), "writable")?;
    }
    let good = put(&rig, "mcp-link")?;
    let elsewhere = rig.installed.dir.join("mcp-real");
    std::fs::create_dir_all(&elsewhere)?;
    chmod(&elsewhere, 0o755)?;
    std::fs::copy(good.join("kioku-mcp"), elsewhere.join("kioku-mcp"))?;
    chmod(&elsewhere.join("kioku-mcp"), 0o755)?;
    std::fs::remove_file(good.join("kioku-mcp"))?;
    symlink(elsewhere.join("kioku-mcp"), good.join("kioku-mcp"))?;
    assert_eq!(run_at(&rig, &good.join("kioku"))?.code, 0);
    chmod(&elsewhere, 0o757)?;
    untrusted(&rig, &good.join("kioku"), &elsewhere, "writable")?;
    Ok(())
}

/// Checks that the hookup of Antigravity refuses with 1 and says what `what` cannot be written in a line of settings.
fn does_not_fit(rig: &Rig, exe: &Path, what: &str) -> TestResult {
    let before = rig.snapshot()?;
    let out = run_on(rig, exe, "antigravity")?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_eq!(
        out.stderr.lines().next().unwrap_or_default(),
        format!("kioku: {what} cannot be written in a settings line: {NOT_QUOTED}")
    );
    let hints: Vec<&str> = out.stderr.lines().skip(1).collect();
    assert!(
        !hints.is_empty() && hints.iter().all(|l| l.starts_with("hint: ")),
        "{out:?}"
    );
    assert!(
        out.stderr
            .bytes()
            .all(|b| b == b'\n' || (0x20..0x7f).contains(&b)),
        "{out:?}"
    );
    assert_eq!(rig.snapshot()?, before);
    Ok(())
}

// a `$`, a double quote, a backtick, a `\`, a `%` or a control character in the path of the executable is refused in a
// line of a shell, with the name of what does not fit: `sh` or `cmd.exe` would read it inside the double quotes.
#[test]
fn a_path_that_does_not_fit_in_a_line_is_refused() -> TestResult {
    let rig = Rig::new(true)?;
    for name in [
        "with$dollar",
        "with\"double",
        "with`tick",
        "with\\back",
        "with%percent",
        "with\ttab",
    ] {
        let dir = put(&rig, name)?;
        does_not_fit(&rig, &dir.join("kioku"), "the executable path")?;
    }
    Ok(())
}

// the program for assistants goes in a block of JSON and never in a line of a shell: a link into a folder with a space is
// shown, for Claude Code and for Antigravity, with the path it leads to.
#[test]
fn the_path_of_the_program_for_assistants_may_have_a_space() -> TestResult {
    let rig = Rig::new(true)?;
    let good = put(&rig, "mcp-space")?;
    let spaced = rig.installed.dir.join("a folder with spaces");
    std::fs::create_dir_all(&spaced)?;
    chmod(&spaced, 0o755)?;
    std::fs::copy(good.join("kioku-mcp"), spaced.join("kioku-mcp"))?;
    chmod(&spaced.join("kioku-mcp"), 0o755)?;
    std::fs::remove_file(good.join("kioku-mcp"))?;
    symlink(spaced.join("kioku-mcp"), good.join("kioku-mcp"))?;
    let real = std::fs::canonicalize(spaced.join("kioku-mcp"))?
        .display()
        .to_string();
    for platform in ["claude-code", "antigravity"] {
        let out = run_on(&rig, &good.join("kioku"), platform)?;
        assert_eq!(out.code, 0, "{platform}: {out:?}");
        assert!(out.stdout.contains(&real), "{platform}: {out:?}");
    }
    Ok(())
}

/// A house with the owner `pat` and the agent `bo` in a folder whose name has a `$`, which does not fit in a line.
fn unquoted_house(rig: &Rig) -> Result<String, Box<dyn std::error::Error>> {
    let spaced = rig.sandbox.root().join("a house of $USER");
    std::fs::create_dir_all(&spaced)?;
    let text = spaced.display().to_string();
    let made = rig
        .call(&["admin", "init", "--owner", "pat"])
        .home_var(&text)
        .run()?;
    assert_eq!(made.code, 0, "{made:?}");
    let added = rig
        .call(&["admin", "agent", "add", "bo"])
        .home_var(&text)
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    Ok(text)
}

// the path of the house counts too in a line of a shell; a hook that is a program and its words takes it as it is.
#[test]
fn the_path_of_the_house_has_to_fit_too() -> TestResult {
    let rig = Rig::new(true)?;
    let text = unquoted_house(&rig)?;
    let out = rig
        .call(&["admin", "hookup", "antigravity", "--agent", "bo"])
        .home_var(&text)
        .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_eq!(
        out.stderr.lines().next().unwrap_or_default(),
        format!("kioku: the house path cannot be written in a settings line: {NOT_QUOTED}")
    );
    let words = rig
        .call(&["admin", "hookup", "claude-code", "--agent", "bo"])
        .home_var(&text)
        .run()?;
    assert_eq!(words.code, 0, "{words:?}");
    assert!(words.stdout.contains(&format!("\"{text}\"")), "{words:?}");
    Ok(())
}

// what is not trusted is judged before the path of the house too: a program that others write and a house with a `$` is
// refused for the program.
#[test]
fn trust_is_judged_before_the_characters_of_the_house() -> TestResult {
    let rig = Rig::new(true)?;
    let text = unquoted_house(&rig)?;
    let dir = put(&rig, "writable")?;
    chmod(&dir.join("kioku"), 0o757)?;
    let out = hookup::Call::new(
        &rig.sandbox,
        &dir.join("kioku"),
        &["admin", "hookup", "antigravity", "--agent", "bo"],
    )
    .home_var(&text)
    .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let first = out.stderr.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("kioku: the executable cannot be hooked up: ")
            && first.ends_with(" is writable by other users"),
        "{out:?}"
    );
    Ok(())
}

// a program for assistants that cannot be looked at (here, a link that points at itself) is not one that is missing: it is
// refused and nothing is shown.
#[test]
fn a_program_for_assistants_that_cannot_be_looked_at_is_refused() -> TestResult {
    let rig = Rig::new(true)?;
    let dir = put(&rig, "loop")?;
    std::fs::remove_file(dir.join("kioku-mcp"))?;
    symlink(dir.join("kioku-mcp"), dir.join("kioku-mcp"))?;
    let before = rig.snapshot()?;
    let out = run_at(&rig, &dir.join("kioku"))?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let first = out.stderr.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("kioku: the executable cannot be hooked up: ")
            && first.contains("kioku-mcp")
            && first.contains("cannot be looked at"),
        "{out:?}"
    );
    let hints: Vec<&str> = out.stderr.lines().skip(1).collect();
    assert!(
        !hints.is_empty() && hints.iter().all(|l| l.starts_with("hint: ")),
        "{out:?}"
    );
    assert_eq!(rig.snapshot()?, before);
    Ok(())
}

// what is not trusted is judged before what does not fit: a folder with a `$` that others write is refused for the
// second.
#[test]
fn trust_is_judged_before_the_characters() -> TestResult {
    let rig = Rig::new(true)?;
    let dir = put(&rig, "bad$dollar")?;
    chmod(&dir, 0o757)?;
    let out = run_on(&rig, &dir.join("kioku"), "antigravity")?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stderr
            .starts_with("kioku: the executable cannot be hooked up: "),
        "{out:?}"
    );
    assert!(BUILD_FIRST.contains("build the workspace first"));
    Ok(())
}
