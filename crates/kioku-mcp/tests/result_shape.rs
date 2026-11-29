//! The shape of what comes back from a call: the text, the mark of error, the status and the second block.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::json;
use speak::TestResult;

// a command that goes well: one block, not an error, and the status 0 as a whole number in an object with only `status`.
#[test]
fn a_command_that_goes_well_has_one_block_no_error_and_status_0() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let reply = server.run(2, &["health"], None)?;
    assert_eq!(reply.blocks.len(), 1, "{reply:?}");
    assert!(reply.text().starts_with("kioku ok | "), "{reply:?}");
    assert_eq!(reply.is_error, Some(false), "{reply:?}");
    assert_eq!(reply.structured, Some(json!({"status": 0})), "{reply:?}");
    let number = reply
        .structured
        .as_ref()
        .and_then(|value| value.get("status"))
        .ok_or("no status")?;
    assert!(
        number.is_i64(),
        "the status is not a whole number: {number}"
    );
    server.finish()?;
    Ok(())
}

// a command that fails: marked as an error, the status of the terminal and, behind the text, `exit status <n>`.
#[test]
fn a_command_that_fails_is_an_error_with_its_status_and_a_second_block() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let refusal = server.run(2, &["show", "999"], None)?;
    assert_eq!(refusal.is_error, Some(true), "{refusal:?}");
    assert_eq!(
        refusal.structured,
        Some(json!({"status": 1})),
        "{refusal:?}"
    );
    assert_eq!(refusal.blocks.len(), 2, "{refusal:?}");
    assert_eq!(
        refusal.blocks.get(1).map(String::as_str),
        Some("exit status 1")
    );
    let wrong = server.run(3, &["list", "--bogus"], None)?;
    assert_eq!(wrong.structured, Some(json!({"status": 2})), "{wrong:?}");
    assert_eq!(
        wrong.blocks.get(1).map(String::as_str),
        Some("exit status 2")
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
