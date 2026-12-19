//! `kioku-mcp` enforces the same personal-drawer read permission as `kioku`: an agent without `--personal` is refused
//! on `memory_show`, `memory_search`, `memory_thing`, `memory_brief` and `memory_command`, while the owner and an
//! agent with `--personal` read as before.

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

fn seed_personal(sandbox: &Sandbox) -> Result<(String, String), Box<dyn std::error::Error>> {
    sandbox.full_house()?;
    let opened = sandbox
        .kioku(&[
            "open",
            "--drawer",
            "personal",
            "--why",
            "private check",
            "Private task",
        ])
        .agent("pat")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let task_id = opened
        .stdout
        .split_whitespace()
        .nth(1)
        .ok_or("missing task id")?
        .to_owned();
    let saved = sandbox
        .kioku(&[
            "save",
            "--task",
            &task_id,
            "--kind",
            "knowledge",
            "--thing",
            "Private Vault:site",
            "--",
            "Private combo",
            "mcp-personal-secret-987 Private Vault code",
        ])
        .agent("pat")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let mem_id = saved
        .stdout
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .ok_or("missing mem id")?
        .to_owned();
    Ok((mem_id, task_id))
}

#[test]
fn mcp_refuses_personal_reads_without_permission_and_allows_owner_and_allowed_agent() -> TestResult
{
    let sandbox = Sandbox::new()?;
    let (mem_id, task_id) = seed_personal(&sandbox)?;

    // Unpermitted agent `bo`: every personal read path is refused and never leaks secrets.
    let mut bo = sandbox.launch().agent("bo").start()?;
    bo.handshake()?;
    for (id, tool, args) in [
        (2, "memory_show", json!({"what": mem_id})),
        (3, "memory_show", json!({"what": task_id})),
        (
            4,
            "memory_search",
            json!({"words": "mcp-personal-secret-987", "drawer": "personal"}),
        ),
        (
            5,
            "memory_search",
            json!({"words": "mcp-personal-secret-987", "task": task_id}),
        ),
        (
            6,
            "memory_thing",
            json!({"name": "Private Vault", "drawer": "personal"}),
        ),
        (7, "memory_brief", json!({"drawer": "personal"})),
        (
            8,
            "memory_command",
            json!({"words": ["list", "--saved", "--drawer", "personal"]}),
        ),
    ] {
        let reply = bo.call(id, tool, &args)?;
        assert_eq!(
            reply.is_error,
            Some(true),
            "bo should be refused on {tool}: {reply:?}"
        );
        let text = text_of(&reply);
        assert!(
            text.contains("personal") && (text.contains("--personal") || text.contains("owner")),
            "bo refusal on {tool} must state cause and remedy: {text}"
        );
        assert!(!text.contains("mcp-personal-secret-987"), "{text}");
        assert!(!text.contains("Private combo"), "{text}");
    }
    let plain = bo.call(
        9,
        "memory_search",
        &json!({"words": "mcp-personal-secret-987"}),
    )?;
    assert_ne!(plain.is_error, Some(true), "{plain:?}");
    assert!(
        !text_of(&plain).contains("in the personal drawer"),
        "{plain:?}"
    );
    bo.finish()?;

    // Owner `pat` and allowed agent `ana` (--personal): read works as before.
    for reader in ["pat", "ana"] {
        let mut client = sandbox.launch().agent(reader).start()?;
        client.handshake()?;
        let shown = client.call(2, "memory_show", &json!({"what": mem_id}))?;
        assert_ne!(shown.is_error, Some(true), "{reader} {shown:?}");
        assert!(
            text_of(&shown).contains("mcp-personal-secret-987"),
            "{reader} {shown:?}"
        );
        let searched = client.call(
            3,
            "memory_search",
            &json!({"words": "mcp-personal-secret-987", "drawer": "personal"}),
        )?;
        assert_ne!(searched.is_error, Some(true), "{reader} {searched:?}");
        assert!(
            text_of(&searched).contains("Private combo"),
            "{reader} {searched:?}"
        );
        let thing = client.call(
            4,
            "memory_thing",
            &json!({"name": "Private Vault", "drawer": "personal"}),
        )?;
        assert_ne!(thing.is_error, Some(true), "{reader} {thing:?}");
        assert!(
            text_of(&thing).contains("Private combo"),
            "{reader} {thing:?}"
        );
        client.finish()?;
    }
    Ok(())
}
