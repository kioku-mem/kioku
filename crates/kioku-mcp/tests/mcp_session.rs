//! The server has a session with any client: its own when nobody gives one, one given back in the field `session`, and
//! the one of the environment when there is one.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::json;
use speak::{Server, TestResult, own_refusal};
use std::error::Error;

/// The session an answer names on its first line, `session <name> | ...`.
fn named(text: &str) -> String {
    text.strip_prefix("session ")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned()
}

fn started(sandbox: &Sandbox) -> Result<Server, Box<dyn Error>> {
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    Ok(server)
}

// M8: with no session from anybody the server makes one of its own, named `mcp-...`, that every tool uses and that the
// answer of a note names; a server
// started again makes another, and the field `session` gives back the first one with its notes; a text that is not a
// session name is refused; a session of the environment wins over the one the server would make.
#[test]
fn m8_the_server_has_a_session_with_a_client_that_gives_none() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let task = sandbox
        .ok("bo", &["open", "--why", "The gate sags", "Mend the gate"])?
        .task_id();
    let mut first = started(&sandbox)?;
    let noted = first.call(
        2,
        "memory_session",
        &json!({"do": "pending", "key": "probe", "text": "Check the gate"}),
    )?;
    assert_eq!(noted.status(), Some(0), "{noted:?}");
    first.call(3, "memory_take_task", &json!({"task": task}))?;
    let shown = first.call(4, "memory_session", &json!({"do": "show"}))?;
    let own = named(shown.text());
    assert!(own.starts_with("mcp-"), "{shown:?}");
    assert_eq!(
        noted.text().lines().next(),
        Some(format!("noted probe | pending | 1 of 8 | session {own}").as_str()),
        "the answer of a note names the session the server made"
    );
    assert!(shown.text().contains("Check the gate"), "{shown:?}");
    assert!(shown.text().contains(&format!("rung {task}")), "{shown:?}");
    first.finish()?;
    let mut again = started(&sandbox)?;
    let other = again.call(2, "memory_session", &json!({"do": "show"}))?;
    assert!(
        named(other.text()).starts_with("mcp-") && named(other.text()) != own,
        "{other:?}"
    );
    assert!(!other.text().contains("Check the gate"), "{other:?}");
    let back = again.call(3, "memory_session", &json!({"do": "show", "session": own}))?;
    assert!(
        back.text().contains("Check the gate") && named(back.text()) == own,
        "{back:?}"
    );
    let wrong = again.tool_raw(
        4,
        "memory_session",
        &json!({"do": "show", "session": "no such/session"}),
    )?;
    let (cause, _) = own_refusal(&wrong, "a session that is not a name")?;
    assert!(cause.contains("session"), "{cause}");
    let close = again.call(5, "memory_close_session", &json!({"session": own}))?;
    assert_eq!(close.status(), Some(4), "{close:?}");
    assert!(close.text().contains("probe"), "{close:?}");
    again.finish()?;
    let mut given = sandbox.launch().agent("bo").session("given-1").start()?;
    given.handshake()?;
    let shown = given.call(2, "memory_session", &json!({"do": "show"}))?;
    assert_eq!(named(shown.text()), "given-1", "{shown:?}");
    given.finish()?;
    Ok(())
}
