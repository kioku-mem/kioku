//! The tools of the server, each named for what it is for: the list and its order, what each tool says of itself, the
//! instructions, and that each tool runs its command and answers what the terminal answers, whatever the client.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use serde_json::{Value, json};
use speak::{Server, TestResult};
use std::error::Error;
use twin::{Call, run_twin};

/// The tools of the contract, in their order, with the command each one ends its description with.
const TOOLS: [(&str, &str); 15] = [
    ("memory_brief", "kioku brief"),
    ("memory_search", "kioku search"),
    ("memory_show", "kioku show"),
    ("memory_thing", "kioku thing"),
    ("memory_save", "kioku save"),
    ("memory_supersede", "kioku supersede"),
    ("memory_jot", "kioku jot"),
    ("memory_open_task", "kioku open"),
    ("memory_take_task", "kioku take"),
    ("memory_note_task", "kioku note"),
    ("memory_park_task", "kioku park"),
    ("memory_close_task", "kioku close"),
    ("memory_session", "kioku session"),
    ("memory_close_session", "kioku session close"),
    ("memory_command", "kioku <words>"),
];

/// The tools that only read, and the ones a client loads without being asked.
const READ_ONLY: [&str; 3] = ["memory_search", "memory_show", "memory_thing"];
const ALWAYS: [&str; 12] = [
    "memory_brief",
    "memory_search",
    "memory_show",
    "memory_thing",
    "memory_save",
    "memory_supersede",
    "memory_open_task",
    "memory_take_task",
    "memory_note_task",
    "memory_close_task",
    "memory_session",
    "memory_command",
];

fn listed(sandbox: &Sandbox) -> Result<(Value, Vec<Value>), Box<dyn Error>> {
    let mut server = sandbox.launch().agent("bo").start()?;
    let opening = server.handshake()?;
    let tools = server.tools(2)?;
    server.finish()?;
    Ok((opening, tools))
}

fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or("")
}

/// One step of the tour: the words for the terminal, the input it reads, and the call of the server.
type Step = (Vec<String>, Option<&'static str>, Call);

/// A step whose terminal words are written in one text, split at each `|`.
fn step(words: &str, input: Option<&'static str>, call: Call) -> Step {
    (words.split('|').map(str::to_owned).collect(), input, call)
}

/// The tour of the brief and of the tasks being opened, with every option of `memory_open_task`.
fn tour_open(task: &str) -> Vec<Step> {
    let tool = Call::tool;
    vec![
        step(
            "brief|--drawer|app",
            None,
            tool("memory_brief", json!({"drawer": "app"})),
        ),
        step(
            &format!(
                "open|--drawer|app|--why|Oil|--name|oil|--description|Oil it|--done-when|It turns|--after|{task}|--new|--|Oil the hinge"
            ),
            None,
            tool(
                "memory_open_task",
                json!({"title": "Oil the hinge", "why": "Oil", "drawer": "app", "name": "oil", "description": "Oil it", "done_when": "It turns", "after": task, "new": true}),
            ),
        ),
        step(
            "open|--for|owner|--why|Buy|--|Buy new paint",
            None,
            tool(
                "memory_open_task",
                json!({"title": "Buy new paint", "why": "Buy", "for_owner": true}),
            ),
        ),
        step(
            &format!("open|--parent|{task}|--why|Paint|--|Paint the gate"),
            None,
            tool(
                "memory_open_task",
                json!({"title": "Paint the gate", "why": "Paint", "parent": task}),
            ),
        ),
        step(
            "open|--why|Noise|--idea|A quieter gate",
            None,
            tool(
                "memory_open_task",
                json!({"title": "A quieter gate", "why": "Noise", "idea": true}),
            ),
        ),
    ]
}

/// The tour of the memories: save, search, show, thing, supersede and jot, with every field each has.
fn tour_memories(task: &str) -> Vec<Step> {
    let tool = Call::tool;
    vec![
        step(
            &format!("save|--kind|lesson|--task|{task}|--thing|gatepost:machine|--|Gate hinge|-"),
            Some("Oil the gate hinge twice a year."),
            tool(
                "memory_save",
                json!({"kind": "lesson", "title": "Gate hinge", "body": "Oil the gate hinge twice a year.", "task": task, "things": ["gatepost:machine"]}),
            ),
        ),
        step(
            "save|--kind|knowledge|--drawer|app|--|Fence wire|-",
            Some("The fence wire is galvanised steel."),
            tool(
                "memory_save",
                json!({"kind": "knowledge", "title": "Fence wire", "body": "The fence wire is galvanised steel.", "drawer": "app"}),
            ),
        ),
        step(
            "save|--kind|decision|--|Gate paint|-",
            Some("The gate is painted green, it matches the door."),
            tool(
                "memory_save",
                json!({"kind": "decision", "title": "Gate paint", "body": "The gate is painted green, it matches the door."}),
            ),
        ),
        step(
            "search|--limit|3|--|gate|hinge",
            None,
            tool("memory_search", json!({"words": "gate hinge", "limit": 3})),
        ),
        step(
            &format!("search|--task|{task}|--|hinge"),
            None,
            tool("memory_search", json!({"words": "hinge", "task": task})),
        ),
        step(
            "search|--drawer|app|--|wire",
            None,
            tool("memory_search", json!({"words": "wire", "drawer": "app"})),
        ),
        step("show|1", None, tool("memory_show", json!({"what": "1"}))),
        step(
            &format!("show|--all|{task}"),
            None,
            tool("memory_show", json!({"what": task, "all": true})),
        ),
        step(
            "thing|gatepost:machine|--all|--all-cables",
            None,
            tool(
                "memory_thing",
                json!({"name": "gatepost", "kind": "machine", "all_cables": true}),
            ),
        ),
        step(
            "thing|gatepost|--drawer|home",
            None,
            tool(
                "memory_thing",
                json!({"name": "gatepost", "drawer": "home"}),
            ),
        ),
        step(
            "supersede|1|--reason|Twice is too often|--merge|3|--|Gate hinge yearly|-",
            Some("Oil the gate hinge once a year."),
            tool(
                "memory_supersede",
                json!({"number": 1, "reason": "Twice is too often", "title": "Gate hinge yearly", "body": "Oil the gate hinge once a year.", "merge": [3]}),
            ),
        ),
        step(
            &format!("jot|--task|{task}|--|the hinge is on the left"),
            None,
            tool(
                "memory_jot",
                json!({"text": "the hinge is on the left", "task": task}),
            ),
        ),
    ]
}

/// The tour of the work on a task and of the session, up to its close, and one command of the generic tool.
fn tour_work(task: &str, shed: &str) -> Vec<Step> {
    let tool = Call::tool;
    vec![
        step(
            &format!("take|{task}"),
            None,
            tool("memory_take_task", json!({"task": task})),
        ),
        step(
            &format!("note|{task}|Bought the oil"),
            None,
            tool(
                "memory_note_task",
                json!({"task": task, "text": "Bought the oil"}),
            ),
        ),
        step(
            &format!("park|{task}|--note|Waits for dry weather"),
            None,
            tool(
                "memory_park_task",
                json!({"task": task, "note": "Waits for dry weather"}),
            ),
        ),
        step(
            "session|agree|steps|Work in small steps",
            None,
            tool(
                "memory_session",
                json!({"do": "agree", "key": "steps", "text": "Work in small steps"}),
            ),
        ),
        step(
            "session|pending|--from|pat|check|Check the paint",
            None,
            tool(
                "memory_session",
                json!({"do": "pending", "key": "check", "text": "Check the paint", "from": "pat"}),
            ),
        ),
        step(
            "session|show",
            None,
            tool("memory_session", json!({"do": "show"})),
        ),
        step(
            "session|drop|check",
            None,
            tool("memory_session", json!({"do": "drop", "key": "check"})),
        ),
        step(
            &format!("close|{shed}|--done|--reason|The shed is shut|--proof|4"),
            None,
            tool(
                "memory_close_task",
                json!({"task": shed, "outcome": "done", "reason": "The shed is shut", "proof": "4"}),
            ),
        ),
        step(
            &format!("close|{task}|--abandoned|--reason|No paint left|--close-children"),
            None,
            tool(
                "memory_close_task",
                json!({"task": task, "outcome": "abandoned", "reason": "No paint left", "close_children": true}),
            ),
        ),
        step(
            "session|close",
            None,
            tool("memory_close_session", json!({})),
        ),
        step("list|--all", None, Call::words(&["list", "--all"], None)),
    ]
}

/// Every tool with every field it has, next to the words of the table that the terminal runs for it.
fn tour(task: &str, shed: &str) -> Vec<Step> {
    let mut steps = tour_open(task);
    steps.extend(tour_memories(task));
    steps.extend(tour_work(task, shed));
    steps
}

// the server lists the fifteen tools of the contract, in their order, each with a closed schema; a tool that does
// not exist is an error of the protocol; and each tool, given every field it has, says and leaves what the terminal
// says and leaves for the words of the table.
#[test]
fn fifteen_tools_in_order_and_each_runs_the_words_of_its_command() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let (_, tools) = listed(&sandbox)?;
    let names: Vec<&str> = tools.iter().map(|tool| text(tool, "/name")).collect();
    let wanted: Vec<&str> = TOOLS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, wanted);
    for tool in &tools {
        assert_eq!(
            tool.pointer("/inputSchema/additionalProperties"),
            Some(&json!(false)),
            "{tool}"
        );
    }
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let missing = server.tool_raw(2, "search", &json!({"words": "gate"}))?;
    assert!(
        missing.get("error").is_some() && missing.get("result").is_none(),
        "{missing}"
    );
    server.finish()?;
    let task = sandbox
        .ok("bo", &["open", "--why", "The gate sags", "Mend the gate"])?
        .task_id();
    let shed = sandbox
        .ok("bo", &["open", "--why", "Rain gets in", "Shut the shed"])?
        .task_id();
    for (words, input, call) in tour(&task, &shed) {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let both = run_twin(&sandbox, (Some("bo"), None, None), (&words, input), &call)?;
        assert_eq!(
            both.server.status(),
            Some(0),
            "{words:?}: {:?}",
            both.server
        );
    }
    Ok(())
}

fn first_sentence(description: &str) -> &str {
    description.split(". ").next().unwrap_or(description)
}

fn check_described(tool: &Value, ends: &str) {
    let name = text(tool, "/name");
    let description = text(tool, "/description");
    assert!(
        !description.is_empty() && description.len() <= 600 && description.is_ascii(),
        "{name}"
    );
    assert!(
        first_sentence(description).len() <= 200,
        "{name}: {description}"
    );
    assert!(
        description.ends_with(&format!("(command `{ends}`)")),
        "{name}: {description}"
    );
    assert!(
        !description.contains("MUST") && !description.contains("IMPORTANT"),
        "{name}"
    );
    let fields = tool
        .pointer("/inputSchema/properties")
        .and_then(Value::as_object);
    for (field, schema) in fields.into_iter().flatten() {
        assert!(text(schema, "/description").len() >= 12, "{name}.{field}");
    }
    assert!(!tool.to_string().contains("exclusiveM"), "{name}");
    assert!(!text(tool, "/title").is_empty(), "{name}");
    let hints = tool.get("annotations").cloned().unwrap_or_default();
    let reads = READ_ONLY.contains(&name);
    assert_eq!(hints.get("readOnlyHint"), Some(&json!(reads)), "{name}");
    assert_eq!(hints.get("idempotentHint"), Some(&json!(reads)), "{name}");
    assert_eq!(hints.get("destructiveHint"), Some(&json!(false)), "{name}");
    assert_eq!(hints.get("openWorldHint"), Some(&json!(false)), "{name}");
    let always = tool.pointer("/_meta/anthropic~1alwaysLoad").cloned();
    assert_eq!(
        always,
        ALWAYS.contains(&name).then_some(json!(true)),
        "{name}"
    );
}

// each description fits 600 letters of ASCII, its first sentence 200, it does not shout and it ends with its
// command; each field says what goes in it; a closed list is an enum; there is a title and the four hints, the three
// that read are read only, and all but jot, park and the close of the session load always; a boolean and an integer
// also come as text.
#[test]
fn what_a_model_reads_of_each_tool_is_enough_to_use_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let (_, tools) = listed(&sandbox)?;
    for (tool, (_, ends)) in tools.iter().zip(TOOLS) {
        check_described(tool, ends);
    }
    for (tool, field, values) in [
        (
            4,
            "kind",
            json!(["task", "lesson", "knowledge", "decision"]),
        ),
        (11, "outcome", json!(["done", "abandoned"])),
        (12, "do", json!(["show", "agree", "pending", "drop"])),
    ] {
        let schema = tools
            .get(tool)
            .and_then(|t| t.pointer(&format!("/inputSchema/properties/{field}")));
        assert_eq!(schema.and_then(|s| s.get("enum")), Some(&values), "{field}");
    }
    let task = sandbox
        .ok("bo", &["open", "--why", "The gate sags", "Mend the gate"])?
        .task_id();
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let limit = server.call(2, "memory_search", &json!({"words": "gate", "limit": "2"}))?;
    assert_eq!(limit.status(), Some(0), "{limit:?}");
    let all = server.call(3, "memory_show", &json!({"what": task, "all": "true"}))?;
    assert_eq!(all.status(), Some(0), "{all:?}");
    let not = server.call(4, "memory_show", &json!({"what": task, "all": "false"}))?;
    assert_eq!(not.status(), Some(0), "{not:?}");
    server.finish()?;
    Ok(())
}

// the instructions fit 2000 bytes of ASCII, their first paragraph says alone in 250 letters what the memory is and
// when to use it, they name every tool and no other, and they say how a hint written as a command reads.
#[test]
fn the_instructions_are_short_and_name_every_tool_and_no_other() -> TestResult {
    let sandbox = Sandbox::new()?;
    let (opening, _) = listed(&sandbox)?;
    let instructions = text(&opening, "/instructions");
    assert!(!instructions.is_empty() && instructions.len() <= 2000 && instructions.is_ascii());
    let first = instructions
        .split("\n\n")
        .next()
        .unwrap_or_default()
        .replace('\n', " ");
    assert!(first.len() <= 250, "{} letters", first.len());
    assert!(
        first.contains("memory") && first.contains("memory_search"),
        "{first}"
    );
    for (name, _) in TOOLS {
        assert!(instructions.contains(name), "{name}");
    }
    let named = instructions
        .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_'))
        .filter(|word| word.starts_with("memory_"));
    for word in named {
        assert!(TOOLS.iter().any(|(name, _)| *name == word), "{word}");
    }
    assert!(instructions.contains("`kioku show 5` is memory_show"));
    Ok(())
}

// nothing in the server looks at which client it talks to: two clients of other names get the same instructions,
// the same list and the same answer, and that answer is the answer of the command with nothing put before it.
#[test]
fn every_client_gets_the_same_and_the_answer_is_the_answer_of_the_command() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    sandbox.save("bo", "Gate hinge", "Oil the gate hinge twice a year.")?;
    let mut seen = Vec::new();
    for client in ["claude-code", "antigravity"] {
        let mut server: Server = sandbox.launch().agent("bo").session("s1").start()?;
        let opening = server.handshake_as(client)?;
        let tools = server.tools(2)?;
        let first = server.call(3, "memory_search", &json!({"words": "gate"}))?;
        server.finish()?;
        seen.push((
            opening.get("instructions").cloned(),
            tools,
            first.text().to_owned(),
        ));
    }
    assert_eq!(seen.first(), seen.get(1));
    let terminal = sandbox
        .kioku(&["search", "--", "gate"])
        .agent("bo")
        .session("s1")
        .run()?;
    assert_eq!(
        seen.first().map(|(_, _, answer)| answer.as_str()),
        Some(terminal.all().as_str())
    );
    Ok(())
}
