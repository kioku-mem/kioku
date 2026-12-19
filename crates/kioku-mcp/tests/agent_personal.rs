//! `kioku admin agent allow|revoke <name> --personal` takes effect immediately for `kioku-mcp` calls,
//! personal refusals over MCP name the exact owner command, and `memory_command` cannot grant itself `--personal`.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::json;
use speak::{Reply, TestResult};

fn text_of(reply: &Reply) -> String {
    reply.blocks.join("\n")
}

fn save_personal(
    server: &mut speak::Server,
    id: i64,
    title: &str,
    body: &str,
) -> Result<Reply, Box<dyn std::error::Error>> {
    server.call(
        id,
        "memory_save",
        &json!({
            "drawer": "personal",
            "kind": "knowledge",
            "title": title,
            "body": body
        }),
    )
}

#[test]
fn mcp_agent_personal_allow_and_revoke_lifecycle() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;

    let mut bo = sandbox.launch().agent("bo").start()?;
    bo.handshake()?;
    let expected_hint = "ask the owner to run 'kioku admin agent allow bo --personal'";

    let save_denied = save_personal(&mut bo, 2, "Diet note", "mcp-allow-secret-42 no shellfish")?;
    assert_eq!(save_denied.is_error, Some(true), "{save_denied:?}");
    assert!(
        text_of(&save_denied).contains(expected_hint),
        "{save_denied:?}"
    );

    let search_denied = bo.call(
        3,
        "memory_search",
        &json!({"words": "shellfish", "drawer": "personal"}),
    )?;
    assert_eq!(search_denied.is_error, Some(true), "{search_denied:?}");
    assert!(
        text_of(&search_denied).contains(expected_hint),
        "{search_denied:?}"
    );

    let self_allow = bo.call(
        4,
        "memory_command",
        &json!({"words": ["admin", "agent", "allow", "bo", "--personal"]}),
    )?;
    assert_eq!(self_allow.is_error, Some(true), "{self_allow:?}");
    assert!(
        text_of(&self_allow).contains("only the owner"),
        "{self_allow:?}"
    );

    let allowed = sandbox
        .kioku(&["admin", "agent", "allow", "bo", "--personal"])
        .run()?;
    assert_eq!(allowed.code, 0, "{allowed:?}");

    let saved = save_personal(&mut bo, 5, "Diet note", "mcp-allow-secret-42 no shellfish")?;
    assert_ne!(saved.is_error, Some(true), "{saved:?}");
    let saved_text = text_of(&saved);
    let mem_id = saved_text
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .ok_or("missing saved memory id")?
        .to_owned();

    let found = bo.call(
        6,
        "memory_search",
        &json!({"words": "mcp-allow-secret-42", "drawer": "personal"}),
    )?;
    assert_ne!(found.is_error, Some(true), "{found:?}");
    assert!(
        text_of(&found).contains("mcp-allow-secret-42 no shellfish"),
        "{found:?}"
    );

    let revoked = sandbox
        .kioku(&["admin", "agent", "revoke", "bo", "--personal"])
        .run()?;
    assert_eq!(revoked.code, 0, "{revoked:?}");

    let after_read = bo.call(7, "memory_show", &json!({"what": mem_id}))?;
    assert_eq!(after_read.is_error, Some(true), "{after_read:?}");
    assert!(
        text_of(&after_read).contains(expected_hint),
        "{after_read:?}"
    );
    let after_write = save_personal(&mut bo, 8, "Second note", "should be refused after revoke")?;
    assert_eq!(after_write.is_error, Some(true), "{after_write:?}");
    bo.finish()?;

    let mut pat = sandbox.launch().agent("pat").start()?;
    pat.handshake()?;
    let owner_show = pat.call(2, "memory_show", &json!({"what": mem_id}))?;
    assert_ne!(owner_show.is_error, Some(true), "{owner_show:?}");
    assert!(
        text_of(&owner_show).contains("mcp-allow-secret-42 no shellfish"),
        "{owner_show:?}"
    );
    pat.finish()?;
    Ok(())
}
