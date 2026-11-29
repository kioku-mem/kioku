//! What the server announces: its name, its instructions and its one tool, in both forms of the protocol.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::{Value, json};
use speak::{Server, TestResult};

const MARK: &str = "Zebracanary7731";

/// The copy of the announcement kept in the repository.
fn saved() -> Result<Value, Box<dyn std::error::Error>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("announcement.json");
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// What a start announces: the name, the instructions and the tools.
fn announced(server: &mut Server) -> Result<Value, Box<dyn std::error::Error>> {
    let opening = server.handshake()?;
    let tools = server.tools(2)?;
    Ok(json!({
        "name": opening.pointer("/serverInfo/name"),
        "instructions": opening.get("instructions"),
        "tools": tools,
    }))
}

// the tool list holds one tool, `kioku`, with a closed schema of two fields that says it is not read only.
#[test]
fn the_tool_list_holds_one_tool_named_kioku_with_a_closed_schema() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let tools = server.tools(2)?;
    assert_eq!(tools.len(), 1, "{tools:?}");
    let tool = tools.first().ok_or("no tool")?;
    assert_eq!(tool.get("name"), Some(&json!("kioku")));
    let schema = tool.get("inputSchema").ok_or("no schema")?;
    assert_eq!(schema.get("type"), Some(&json!("object")));
    assert_eq!(schema.get("required"), Some(&json!(["args"])));
    assert_eq!(schema.get("additionalProperties"), Some(&json!(false)));
    assert_eq!(
        schema.pointer("/properties/args/type"),
        Some(&json!("array"))
    );
    assert_eq!(
        schema.pointer("/properties/args/items/type"),
        Some(&json!("string"))
    );
    let input = schema
        .pointer("/properties/input/type")
        .ok_or("no input type")?;
    assert!(input.to_string().contains("string"), "{input}");
    let fields = schema
        .get("properties")
        .and_then(Value::as_object)
        .ok_or("no fields")?;
    assert_eq!(fields.len(), 2, "{fields:?}");
    let hints = tool.get("annotations").ok_or("no annotations")?;
    assert_ne!(hints.get("readOnlyHint"), Some(&json!(true)), "{hints}");
    assert_eq!(hints.get("openWorldHint"), Some(&json!(false)));
    server.finish()?;
    Ok(())
}

// the name, the instructions, the description and the schema are the copy kept in the repository, letter by letter.
#[test]
fn the_announcement_is_the_saved_copy_letter_by_letter() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let mut server = sandbox.launch().agent("bo").start()?;
    let now = announced(&mut server)?;
    server.finish()?;
    let copy = saved()?;
    assert_eq!(now.get("name"), copy.get("name"));
    assert_eq!(now.get("instructions"), copy.get("instructions"));
    assert_eq!(now.get("tools"), Some(&json!([copy.get("tool")])));
    Ok(())
}

// two starts announce the same although the memory changed between them, with another caller and with no house.
#[test]
fn the_announcement_is_the_same_in_every_start_whatever_the_memory_holds() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo", "ana"])?;
    let mut first = sandbox.launch().agent("bo").start()?;
    let before = announced(&mut first)?;
    first.finish()?;
    sandbox.save("bo", &format!("{MARK} title"), &format!("{MARK} body"))?;
    let task = sandbox
        .kioku(&["open", "--why", &format!("{MARK} why"), MARK])
        .agent("bo")
        .run()?;
    assert_eq!(task.code, 0, "{task:?}");
    let jot = sandbox
        .kioku(&["jot", &format!("{MARK} jot")])
        .agent("bo")
        .run()?;
    assert_eq!(jot.code, 0, "{jot:?}");
    let described = sandbox
        .kioku(&[
            "describe",
            "--drawer",
            "home",
            &format!("{MARK} description"),
        ])
        .agent("pat")
        .run()?;
    assert_eq!(described.code, 0, "{described:?}");
    for launch in [
        sandbox.launch().agent("bo"),
        sandbox.launch().agent("ana"),
        sandbox.launch().no_house().dir(&sandbox.outside()),
    ] {
        let mut server = launch.start()?;
        let after = announced(&mut server)?;
        server.finish()?;
        assert_eq!(after, before);
        assert!(
            !after.to_string().contains(MARK),
            "the announcement holds text of the memory"
        );
    }
    Ok(())
}

// the instructions exist, fit a screen and are plain ASCII, and name nothing of the house that wrote them.
#[test]
fn the_instructions_fit_a_screen_and_are_plain_ascii() -> TestResult {
    let sandbox = Sandbox::new()?;
    let mut server = sandbox.launch().start()?;
    let opening = server.handshake()?;
    server.finish()?;
    let text = opening
        .get("instructions")
        .and_then(Value::as_str)
        .ok_or("no instructions")?;
    assert!(text.len() >= 300, "{} bytes", text.len());
    assert!(text.len() <= 3000, "{} bytes", text.len());
    assert!(text.lines().count() <= 40, "{} lines", text.lines().count());
    assert!(text.is_ascii());
    assert!(
        !text
            .chars()
            .any(|letter| letter.is_control() && letter != '\n')
    );
    Ok(())
}

// the server answers with `initialize` for each version of the protocol that has it, and `ping`.
#[test]
fn the_server_answers_the_form_of_the_protocol_with_initialize() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    for (asked, answered) in [
        ("2024-11-05", "2024-11-05"),
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        ("2030-01-01", "2025-11-25"),
    ] {
        let mut server = sandbox.launch().agent("bo").start()?;
        let params = json!({"protocolVersion": asked, "capabilities": {}, "clientInfo": {"name": "by-hand", "version": "0"}});
        let answer = server.request(1, "initialize", &params)?;
        assert_eq!(
            answer.pointer("/result/protocolVersion"),
            Some(&json!(answered)),
            "{asked}"
        );
        server.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        let ping = server.request(2, "ping", &json!({}))?;
        assert_eq!(ping.get("result"), Some(&json!({})));
        let reply = server.run(3, &["health"], None)?;
        assert_eq!(reply.status(), Some(0), "{reply:?}");
        server.finish()?;
    }
    Ok(())
}

// without `initialize` (revision 2026-07-28) the server discovers, lists and runs a command with the `_meta` of each request.
#[test]
fn the_server_answers_the_form_of_the_protocol_without_initialize() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let mut with = sandbox.launch().agent("bo").start()?;
    let known = announced(&mut with)?;
    with.finish()?;
    let meta = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}});
    let mut server = sandbox.launch().agent("bo").start()?;
    let found = server.request(1, "server/discover", &json!({"_meta": meta}))?;
    assert_eq!(
        found.pointer("/result/instructions"),
        known.get("instructions")
    );
    let versions = found
        .pointer("/result/supportedVersions")
        .and_then(Value::as_array)
        .ok_or("no versions")?;
    assert!(versions.contains(&json!("2026-07-28")), "{versions:?}");
    let listed = server.request(2, "tools/list", &json!({"_meta": meta}))?;
    assert_eq!(listed.pointer("/result/tools"), known.get("tools"));
    let call = json!({"name": "kioku", "arguments": {"args": ["health"]}, "_meta": meta});
    let answer = server.request(3, "tools/call", &call)?;
    let reply = speak::Reply::parse(&answer)?;
    assert_eq!(reply.status(), Some(0), "{reply:?}");
    assert!(reply.text().starts_with("kioku ok | "), "{reply:?}");
    server.finish()?;
    Ok(())
}

// a line that is not JSON does not stop the server.
#[test]
fn a_line_that_is_not_json_does_not_stop_the_server() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    server.send_raw("this line is not JSON")?;
    let reply = server.run(2, &["health"], None)?;
    assert_eq!(reply.status(), Some(0), "{reply:?}");
    let done = server.finish()?;
    assert_eq!(done.code, Some(0));
    assert!(done.stderr.is_empty(), "{:?}", done.stderr);
    Ok(())
}
