//! When a search finds nothing and the personal drawer has something, it says how to look there, without
//! showing anything of what is inside.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, numbers};
use std::process::Command;

/// A house with the owner `pat`, the agents `kai` (with personal permission), `bo` and `wil` (a worker), a drawer
/// `app`, two personal memories about kappa and one common memory about lambda.
fn ready() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo", "wil:worker"])?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    sandbox.add_drawer("app", "projects/app")?;
    for (title, body) in [
        ("Dentist", "appointment kappa on monday"),
        ("Doctor", "kappa again with ticket #14"),
    ] {
        let saved = sandbox
            .kioku(&[
                "save", "--drawer", "personal", "--kind", "lesson", title, body,
            ])
            .agent("pat")
            .run()?;
        assert_eq!(saved.code, 0, "{saved:?}");
    }
    sandbox.save("pat", "lesson", "Common", "nothing but lambda here")?;
    Ok(sandbox)
}

fn hint_of(out: &harness::Out) -> Option<String> {
    out.stdout
        .lines()
        .find(|line| line.contains(" in the personal drawer: "))
        .map(str::to_owned)
}

// the hint counts what the personal drawer has for readers who may read it, gives the command, and shows nothing of
// what is inside; readers without personal permission get no hint.
#[test]
fn a_search_that_finds_nothing_says_how_many_are_in_the_personal_drawer() -> TestResult {
    let sandbox = ready()?;
    for search in [vec!["search", "kappa"], vec!["search", "--all", "kappa"]] {
        for reader in ["pat", "kai"] {
            let found = sandbox.kioku(&search).agent(reader).run()?;
            assert_eq!(found.code, 0, "{found:?}");
            let hint = hint_of(&found).unwrap_or_default();
            assert!(
                hint.ends_with("2 in the personal drawer: kioku search --drawer personal -- kappa"),
                "{reader} {search:?} {found:?}"
            );
            assert!(numbers(&found).is_empty(), "{found:?}");
            for secret in ["Dentist", "Doctor", "appointment", "monday"] {
                assert!(!found.all().contains(secret), "{secret} leaked: {found:?}");
            }
        }
        for reader in ["bo", "wil"] {
            let found = sandbox.kioku(&search).agent(reader).run()?;
            assert_eq!(found.code, 0, "{found:?}");
            assert!(hint_of(&found).is_none(), "{reader} {search:?} {found:?}");
            assert!(numbers(&found).is_empty(), "{found:?}");
        }
    }
    Ok(())
}

// the command of the hint is typed as it is: what the terminal would break or run is protected.
#[test]
fn the_command_of_the_hint_can_be_typed_as_it_is() -> TestResult {
    let sandbox = ready()?;
    let found = sandbox
        .kioku(&[
            "search",
            "--",
            "kappa",
            "#14",
            ";touch pwned",
            "$(touch pwned2)",
            "o'clock",
            "`touch pwned3`",
        ])
        .agent("kai")
        .run()?;
    let hint = hint_of(&found).unwrap_or_default();
    let (_, command) = hint
        .split_once("in the personal drawer: ")
        .unwrap_or_default();
    assert!(
        command.starts_with("kioku search --drawer personal -- "),
        "{found:?}"
    );
    let tools = sandbox.root().join("tools");
    let empty = sandbox.root().join("typed");
    std::fs::create_dir_all(&tools)?;
    std::fs::create_dir_all(&empty)?;
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_kioku"), tools.join("kioku"))?;
    let typed = Command::new("sh")
        .args(["-c", command])
        .current_dir(&empty)
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", tools.display()))
        .env("HOME", sandbox.user_home())
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", "kai")
        .output()?;
    let text = String::from_utf8_lossy(&typed.stdout).into_owned();
    assert!(typed.status.success(), "{command}: {text}");
    assert_eq!(
        std::fs::read_dir(&empty)?.count(),
        0,
        "the command ran a word: {command}"
    );
    let mut listed: Vec<i64> = text
        .lines()
        .filter_map(|line| line.strip_prefix('#'))
        .filter_map(|rest| rest.split(' ').next()?.parse().ok())
        .collect();
    listed.sort_unstable();
    assert_eq!(listed, [1, 2], "{command}: {text}");
    Ok(())
}

// the hint counts the jots of the personal drawer that are still unverified, and not the reviewed ones.
#[test]
fn the_hint_counts_the_unverified_jots_of_the_personal_drawer() -> TestResult {
    let sandbox = ready()?;
    for text in ["kappa jot kept private", "kappa second jot"] {
        let jotted = sandbox
            .kioku(&["jot", "--drawer", "personal", "--", text])
            .agent("pat")
            .run()?;
        assert_eq!(jotted.code, 0, "{jotted:?}");
    }
    let found = sandbox.kioku(&["search", "kappa"]).agent("kai").run()?;
    assert!(
        hint_of(&found)
            .unwrap_or_default()
            .ends_with("4 in the personal drawer: kioku search --drawer personal -- kappa"),
        "{found:?}"
    );
    assert!(!found.all().contains("kept private"), "{found:?}");
    sandbox
        .raw()?
        .execute_batch("UPDATE jot SET state = 'discarded', reviewed_by = 'pat' WHERE id = 1")?;
    let after = sandbox.kioku(&["search", "kappa"]).agent("kai").run()?;
    assert!(
        hint_of(&after)
            .unwrap_or_default()
            .contains(" 3 in the personal drawer"),
        "{after:?}"
    );
    Ok(())
}

// the hint is not there when the search found something, when the personal drawer has nothing either, when the
// personal drawer was the place asked for, or for an agent without personal permission.
#[test]
fn the_hint_is_only_there_when_the_search_found_nothing_and_the_personal_drawer_has_something()
-> TestResult {
    let sandbox = ready()?;
    let found = sandbox.kioku(&["search", "lambda"]).agent("kai").run()?;
    assert_eq!(numbers(&found), [3], "{found:?}");
    assert!(hint_of(&found).is_none(), "{found:?}");
    let nothing = sandbox
        .kioku(&["search", "zzznothing"])
        .agent("kai")
        .run()?;
    assert!(nothing.stdout.contains("nothing found"), "{nothing:?}");
    assert!(hint_of(&nothing).is_none(), "{nothing:?}");
    let asked = sandbox
        .kioku(&["search", "--drawer", "personal", "zzznothing"])
        .agent("kai")
        .run()?;
    assert!(hint_of(&asked).is_none(), "{asked:?}");
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let app = sandbox.house().join("projects/app");
    let tied = sandbox
        .kioku(&["search", "kappa"])
        .agent("tia")
        .dir(&app)
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    assert!(hint_of(&tied).is_none(), "{tied:?}");
    sandbox.save("pat", "lesson", "Kappa in common", "kappa common body")?;
    let both = sandbox.kioku(&["search", "kappa"]).agent("kai").run()?;
    assert_eq!(numbers(&both), [4], "{both:?}");
    assert!(hint_of(&both).is_none(), "{both:?}");
    Ok(())
}
