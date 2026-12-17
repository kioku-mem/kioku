//! The usage of a command, asked for with `--help` after the command or with `kioku help`: it needs no house, it writes
//! nothing and it ends well.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};

fn ready() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    Ok(sandbox)
}

/// The commands that `kioku help` lists: the first word of each line that is indented by two spaces.
fn listed(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

// `kioku help` lists the commands, and each one of them answers its usage with `--help` after it and with `kioku help`
// before it, the same text, with status 0, nothing on the error output, and with no house to read.
#[test]
fn every_listed_command_answers_its_usage_with_help_after_it_and_with_help_before_it() -> TestResult
{
    let sandbox = Sandbox::new()?;
    let all = sandbox.kioku(&["help"]).no_home().run()?;
    assert_eq!(all.code, 0, "{all:?}");
    assert_eq!(all.stderr, "", "{all:?}");
    let alone = sandbox.kioku(&["--help"]).no_home().run()?;
    assert_eq!(alone.stdout, all.stdout, "{alone:?}");
    let names = listed(&all);
    let mut once = names.clone();
    once.sort();
    once.dedup();
    assert_eq!(
        names.len(),
        once.len(),
        "a command is listed twice: {all:?}"
    );
    for wanted in ["search", "save", "show", "thing", "session", "admin"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}: {all:?}");
    }
    for name in &names {
        let after = sandbox.kioku(&[name, "--help"]).no_home().run()?;
        assert_eq!(after.code, 0, "{name}: {after:?}");
        assert_eq!(after.stderr, "", "{name}: {after:?}");
        let first = format!("usage: kioku {name}");
        assert!(after.stdout.starts_with(&first), "{name}: {after:?}");
        let before = sandbox.kioku(&["help", name]).no_home().run()?;
        assert_eq!(before.code, 0, "{name}: {before:?}");
        assert_eq!(before.stdout, after.stdout, "{name}");
    }
    Ok(())
}

// the usage that is taught is the whole one: `save` names its kind, its task, its drawer and its things, which the line it
// printed when it was badly written did not. A form of several words answers its own usage, and so does a command that
// has a form of the same name in `admin`.
#[test]
fn the_usage_names_the_options_of_the_command() -> TestResult {
    let sandbox = Sandbox::new()?;
    let save = sandbox.kioku(&["help", "save"]).no_home().run()?;
    assert_eq!(save.code, 0, "{save:?}");
    for wanted in ["--kind", "--task", "--drawer", "--thing"] {
        assert!(save.stdout.contains(wanted), "{wanted}: {save:?}");
    }
    // `--new` takes the ticket of the stop, and the help says so: a bare `--new` is refused.
    assert!(save.stdout.contains("[--new <ticket>]"), "{save:?}");
    assert!(save.stdout.contains("gives a ticket"), "{save:?}");
    assert!(!save.stdout.contains("--new saves anyway"), "{save:?}");
    let install = sandbox
        .kioku(&["admin", "install", "--help"])
        .no_home()
        .run()?;
    assert_eq!(install.code, 0, "{install:?}");
    assert!(
        install.stdout.starts_with("usage: kioku admin install"),
        "{install:?}"
    );
    assert!(install.stdout.contains("--package"), "{install:?}");
    Ok(())
}

// `--help` anywhere on the line gives the usage and nothing else happens: no memory is saved, and a text that comes after `--`
// is text.
#[test]
fn help_beside_other_words_writes_nothing_and_after_two_dashes_it_is_text() -> TestResult {
    let sandbox = ready()?;
    let asked = sandbox
        .kioku(&["save", "--kind", "knowledge", "--help", "A title", "A body"])
        .agent("ana")
        .run()?;
    assert_eq!(asked.code, 0, "{asked:?}");
    assert!(asked.stdout.starts_with("usage: kioku save"), "{asked:?}");
    let jotted = sandbox.kioku(&["jot", "--", "--help"]).agent("ana").run()?;
    assert_eq!(jotted.code, 0, "{jotted:?}");
    assert!(!jotted.stdout.contains("usage:"), "{jotted:?}");
    let memories: i64 = sandbox
        .raw()?
        .query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?;
    assert_eq!(memories, 0);
    Ok(())
}

// a command that does not exist has no usage: it is refused as any unknown command is, and it does not end well.
#[test]
fn the_help_of_a_command_that_does_not_exist_is_refused() -> TestResult {
    let sandbox = Sandbox::new()?;
    for args in [&["help", "nonexistent"][..], &["nonexistent", "--help"][..]] {
        let out = sandbox.kioku(args).no_home().run()?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert!(out.stderr.contains("unknown command"), "{out:?}");
        assert_eq!(out.stdout, "", "{out:?}");
    }
    Ok(())
}

// an unknown command and a missing one say so and point at the list of the commands, with the command between backticks
// as every hint writes it.
#[test]
fn an_unknown_or_missing_command_points_at_the_list_of_the_commands() -> TestResult {
    let sandbox = Sandbox::new()?;
    for (args, first) in [
        (&["frobnicate"][..], "kioku: unknown command 'frobnicate'"),
        (&[][..], "kioku: missing command"),
    ] {
        let out = sandbox.kioku(args).no_home().run()?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert_eq!(
            out.stderr,
            format!("{first}\nhint: `kioku --help` lists the commands\n"),
            "{args:?}"
        );
        assert_eq!(out.stdout, "", "{out:?}");
    }
    Ok(())
}

// the words of a group of commands give every form of the commands under them, and the help of admin names every form of
// each of its commands, the second form of a command too.
#[test]
fn a_group_of_commands_answers_every_form_under_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    let agent = sandbox.kioku(&["help", "admin", "agent"]).no_home().run()?;
    assert_eq!(agent.code, 0, "{agent:?}");
    assert!(
        agent.stdout.starts_with("usage: kioku admin agent add "),
        "{agent:?}"
    );
    assert!(
        agent.stdout.contains("   or: kioku admin agent list\n"),
        "{agent:?}"
    );
    let admin = sandbox.kioku(&["help", "admin"]).no_home().run()?;
    assert!(
        admin
            .stdout
            .contains("  kioku admin drawer folder list [<drawer>]\n"),
        "{admin:?}"
    );
    Ok(())
}
