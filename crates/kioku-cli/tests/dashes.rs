//! A double dash ends the options in every command: what comes after it is text, even when it starts with a dash.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

fn ready() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    Ok(sandbox)
}

#[test]
fn save_takes_a_title_and_a_body_that_start_with_a_dash_after_a_double_dash() -> TestResult {
    let sandbox = ready()?;
    let saved = sandbox
        .kioku(&["save", "--kind", "lesson", "--", "--not-an-option", "-"])
        .agent("ana")
        .stdin(b"-x body from the input\n")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let shown = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert!(
        shown.stdout.contains("title: --not-an-option\n"),
        "{shown:?}"
    );
    assert!(
        shown.stdout.contains("> -x body from the input\n"),
        "{shown:?}"
    );
    Ok(())
}

#[test]
fn a_dash_word_without_the_double_dash_is_still_an_unknown_option() -> TestResult {
    let sandbox = ready()?;
    let out = sandbox
        .kioku(&["save", "--kind", "lesson", "--not-an-option", "body"])
        .agent("ana")
        .run()?;
    assert_eq!(out.code, 2, "{out:?}");
    Ok(())
}

#[test]
fn the_options_before_the_double_dash_still_count() -> TestResult {
    let sandbox = ready()?;
    let out = sandbox
        .kioku(&[
            "save", "--kind", "lesson", "--drawer", "nowhere", "--", "t", "b",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("nowhere"), "{out:?}");
    Ok(())
}

#[test]
fn show_and_admin_commands_end_their_options_at_a_double_dash() -> TestResult {
    let sandbox = ready()?;
    sandbox
        .kioku(&["save", "--kind", "lesson", "Title", "Body"])
        .agent("ana")
        .run()?;
    let shown = sandbox.kioku(&["show", "--", "1"]).agent("ana").run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    let added = sandbox
        .kioku(&[
            "admin",
            "drawer",
            "add",
            "--path",
            "projects/app",
            "--",
            "app",
        ])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let listed = sandbox.kioku(&["admin", "drawer", "list"]).run()?;
    assert!(listed.stdout.contains("app | projects/app"), "{listed:?}");
    Ok(())
}
