//! The shape of what comes back from a call: the text, the mark of error and the second block. No result carries
//! structured content: the platforms show the model that instead of the text.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::Value;
use speak::{Reply, TestResult};

// the key `structuredContent` is not in the result, or it is null: both read as "not there".
fn assert_no_structured(reply: &Reply) {
    assert!(
        matches!(reply.structured, None | Some(Value::Null)),
        "the result carries structured content: {reply:?}"
    );
}

// a command that goes well: one block, not an error and no structured content.
#[test]
fn a_command_that_goes_well_has_one_block_no_error_and_no_structured_content() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let reply = server.run(2, &["health"], None)?;
    assert_eq!(reply.blocks.len(), 1, "{reply:?}");
    assert!(reply.text().starts_with("kioku ok | "), "{reply:?}");
    assert_eq!(reply.is_error, Some(false), "{reply:?}");
    assert_no_structured(&reply);
    server.finish()?;
    Ok(())
}

// a command that fails with 1 (a refusal) or 2 (badly written): marked as an error, no structured content and, behind the
// text, `exit status <n>`.
#[test]
fn a_command_that_fails_is_an_error_with_a_second_block_that_says_its_status() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let refusal = server.run(2, &["show", "999"], None)?;
    assert_eq!(refusal.is_error, Some(true), "{refusal:?}");
    assert_no_structured(&refusal);
    assert_eq!(refusal.blocks.len(), 2, "{refusal:?}");
    assert_eq!(
        refusal.blocks.get(1).map(String::as_str),
        Some("exit status 1")
    );
    let wrong = server.run(3, &["list", "--bogus"], None)?;
    assert_eq!(wrong.is_error, Some(true), "{wrong:?}");
    assert_no_structured(&wrong);
    assert_eq!(wrong.blocks.len(), 2, "{wrong:?}");
    assert_eq!(
        wrong.blocks.get(1).map(String::as_str),
        Some("exit status 2")
    );
    server.finish()?;
    Ok(())
}

// a house that does not answer is 3: the same shape, with `exit status 3`.
#[test]
fn a_house_that_does_not_answer_says_exit_status_3_and_has_no_structured_content() -> TestResult {
    let sandbox = Sandbox::new()?;
    let mut server = sandbox
        .launch()
        .agent("bo")
        .no_house()
        .dir(&sandbox.outside())
        .start()?;
    server.handshake()?;
    let reply = server.run(2, &["health"], None)?;
    assert_eq!(reply.is_error, Some(true), "{reply:?}");
    assert_no_structured(&reply);
    assert_eq!(reply.blocks.len(), 2, "{reply:?}");
    assert_eq!(
        reply.blocks.get(1).map(String::as_str),
        Some("exit status 3")
    );
    server.finish()?;
    Ok(())
}

// a stop that asks a question is 4: the same shape, with `exit status 4`.
#[test]
fn a_stop_that_asks_says_exit_status_4_and_has_no_structured_content() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let parent = sandbox
        .ok("bo", &["open", "--why", "wk", "Workwork"])?
        .task_id();
    let old = sandbox
        .ok(
            "bo",
            &["open", "--parent", &parent, "--why", "wv", "Oldstep"],
        )?
        .task_id();
    let closer = sandbox
        .ok(
            "bo",
            &["open", "--parent", &parent, "--why", "wa", "Closerstep"],
        )?
        .task_id();
    let memory = sandbox
        .ok(
            "bo",
            &[
                "save",
                "--task",
                &closer,
                "--kind",
                "lesson",
                "Keys",
                &format!("ka kb kc answers {old}"),
            ],
        )?
        .memory_number();
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let stop = server.run(
        2,
        &[
            "close",
            &closer,
            "--done",
            "--proof",
            &memory,
            "--reason",
            "Keys tuned",
        ],
        None,
    )?;
    assert_eq!(stop.is_error, Some(true), "{stop:?}");
    assert_no_structured(&stop);
    assert_eq!(stop.blocks.len(), 2, "{stop:?}");
    assert_eq!(
        stop.blocks.get(1).map(String::as_str),
        Some("exit status 4")
    );
    server.finish()?;
    Ok(())
}

// the text of a refusal comes back as the terminal wrote it, the line of the error output included and its final line break.
#[test]
fn the_text_comes_back_with_its_final_line_break() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let said = sandbox.kioku(&["show", "999"]).agent("bo").run()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let reply = server.run(2, &["show", "999"], None)?;
    server.finish()?;
    assert!(said.stderr.ends_with('\n'), "{said:?}");
    assert_eq!(reply.text(), said.all());
    Ok(())
}
