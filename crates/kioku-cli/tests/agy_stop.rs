//! `kioku hook antigravity stop`: when the agent wrote work in the turn (a commit, or two files of a drawer) and no order
//! of Kioku moved its ladder, the turn continues once with the notice of the close as its reason, in the native form of
//! the event `Stop`; a turn that already continues, a turn that noted its work, and every failure answer `{}`. The answer
//! always exits with 0, says nothing on the errors and writes nothing in the house.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::{Out, TestResult};
use serde_json::{Value, json};
use std::error::Error;
use std::path::Path;
use stops::{LIMIT, World, dump, units};

const CHAT: &str = "0efbad06-7d3e-4259-bdaf-301894b9056b";

/// The record of an Antigravity chat, one step of JSON in each line.
struct Steps(Vec<Value>);

impl Steps {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn person(mut self, text: &str) -> Self {
        self.0.push(
            json!({"step_index": self.0.len(), "source": "USER_EXPLICIT", "type": "USER_INPUT",
            "status": "DONE", "content": format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>")}),
        );
        self
    }

    fn call(mut self, name: &str, args: &Value) -> Self {
        self.0.push(
            json!({"step_index": self.0.len(), "source": "MODEL", "type": "PLANNER_RESPONSE",
            "status": "DONE", "tool_calls": [{"name": name, "args": args}]}),
        );
        self.0.push(
            json!({"step_index": self.0.len(), "source": "MODEL", "type": "GENERIC",
            "status": "DONE", "content": "ok"}),
        );
        self
    }

    fn write(self, path: &Path) -> Self {
        self.call(
            "write_file",
            &json!({"Path": path.display().to_string(), "Content": "x"}),
        )
    }

    fn command(self, line: &str, cwd: &Path) -> Self {
        self.call(
            "run_command",
            &json!({"CommandLine": line, "Cwd": cwd.display().to_string(), "WaitMsBeforeAsync": 500}),
        )
    }

    fn system(mut self, text: &str) -> Self {
        self.0.push(
            json!({"step_index": self.0.len(), "source": "SYSTEM_SDK", "type": "SYSTEM_MESSAGE",
            "status": "DONE", "content": text}),
        );
        self
    }

    fn answer(mut self, text: &str) -> Self {
        self.0.push(
            json!({"step_index": self.0.len(), "source": "MODEL", "type": "PLANNER_RESPONSE",
            "status": "DONE", "content": text}),
        );
        self
    }

    fn text(&self) -> String {
        let lines: Vec<String> = self.0.iter().map(Value::to_string).collect();
        format!("{}\n", lines.join("\n"))
    }
}

/// The input that Antigravity sends when the loop stops.
fn input(world: &World, record: &Path, continuing: bool) -> Value {
    json!({"conversationId": CHAT, "workspacePaths": [world.forge.display().to_string()],
        "transcriptPath": record.display().to_string(), "artifactDirectoryPath": "/tmp/a", "modelName": "auto",
        "lastUserInput": "build the gate", "hookEventName": "Stop", "cwd": world.forge.display().to_string(),
        "executionNum": 0, "terminationReason": "NO_TOOL_CALL", "fullyIdle": true,
        "continuationActive": continuing})
}

fn run(world: &World, agent: &str, input: &[u8]) -> Result<Out, Box<dyn Error>> {
    world
        .sb
        .kioku(&["hook", "antigravity", "stop"])
        .dir(&world.outside())
        .agent(agent)
        .stdin(input)
        .run()
}

/// Checks what every answer has (status 0, nothing on the errors, one line with one object) and gives the reason when
/// the turn continues, which then is the only other field next to `decision`.
fn reason(out: &Out) -> Result<Option<String>, Box<dyn Error>> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout.matches('\n').count(), 1, "{out:?}");
    let value: Value = serde_json::from_str(&out.stdout)?;
    let object = value.as_object().ok_or("not an object")?;
    if object.is_empty() {
        return Ok(None);
    }
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["decision", "reason"], "{out:?}");
    assert_eq!(object["decision"], "continue", "{out:?}");
    let text = object["reason"].as_str().ok_or("no reason")?.to_owned();
    assert!(!text.is_empty() && units(&text) <= LIMIT, "{text}");
    Ok(Some(text))
}

/// Writes the record and closes the turn as `agent`.
fn close(
    world: &World,
    agent: &str,
    steps: &Steps,
    continuing: bool,
) -> Result<Option<String>, Box<dyn Error>> {
    let path = world.record_path();
    std::fs::write(&path, steps.text())?;
    reason(&run(
        world,
        agent,
        input(world, &path, continuing).to_string().as_bytes(),
    )?)
}

fn two_files(world: &World) -> Steps {
    Steps::new()
        .person("build the gate")
        .write(&world.forge.join("gate.rs"))
        .call(
            "replace_file_content",
            &json!({"TargetFile": world.forge.join("hinge.rs").display().to_string()}),
        )
        .answer("Done.")
}

// two files of a drawer written in the turn, or a commit, with no order of Kioku: the turn continues with the notice,
// which names the drawer and the files and ends with its keys; the house is left as it was.
#[test]
fn work_without_a_note_continues_the_turn_with_the_notice() -> TestResult {
    let world = World::new()?;
    let before = dump(&world.sb)?;
    let text = close(&world, "bo", &two_files(&world), false)?.ok_or("it had to continue")?;
    assert!(text.starts_with("Before closing the turn: "), "{text}");
    assert!(
        text.contains("you changed 2 files of drawer forge"),
        "{text}"
    );
    assert!(
        text.contains("\"gate.rs\"") && text.contains("\"hinge.rs\""),
        "{text}"
    );
    assert!(text.contains(" (bounce: "), "{text}");
    let commit = Steps::new()
        .person("commit it")
        .command("git add -A && git commit -m 'gate'", &world.forge)
        .answer("Done.");
    let text = close(&world, "bo", &commit, false)?.ok_or("it had to continue")?;
    assert!(text.contains("you made a commit in drawer forge"), "{text}");
    assert_eq!(dump(&world.sb)?, before);
    Ok(())
}

// a turn that already continues because of a close is never continued again, whatever its record says.
#[test]
fn a_turn_that_continues_is_not_continued_again() -> TestResult {
    let world = World::new()?;
    assert_eq!(close(&world, "bo", &two_files(&world), true)?, None);
    Ok(())
}

// an order of Kioku that moved the ladder in the turn, from the terminal or from the server of Kioku, covers the work.
#[test]
fn an_order_that_moved_the_ladder_covers_the_work() -> TestResult {
    let world = World::new()?;
    let terminal = two_files(&world).command(
        "kioku save --drawer forge --kind decision 'Gate' 'Built the gate'",
        &world.forge,
    );
    assert_eq!(close(&world, "bo", &terminal, false)?, None);
    let server = two_files(&world).call(
        "call_mcp_tool",
        &json!({"ServerName": "kioku", "ToolName": "memory_save", "Arguments": "{\"title\": \"Gate\"}"}),
    );
    assert_eq!(close(&world, "bo", &server, false)?, None);
    let reading = two_files(&world).call(
        "call_mcp_tool",
        &json!({"ServerName": "kioku", "ToolName": "memory_search", "Arguments": "{\"words\": \"gate\"}"}),
    );
    assert!(close(&world, "bo", &reading, false)?.is_some());
    Ok(())
}

// the same work does not bounce twice in a step: the notice that the platform left as a message of the system, wrapped
// in its own words, says what was already bounced.
#[test]
fn the_same_work_does_not_bounce_twice_in_a_step() -> TestResult {
    let world = World::new()?;
    let first = close(&world, "bo", &two_files(&world), false)?.ok_or("it had to continue")?;
    let wrapped = format!(
        "The following is a <SYSTEM_MESSAGE> not actually sent by the user.\n{first}\n</SYSTEM_MESSAGE>"
    );
    let again = |notice: Option<&str>| {
        let steps = two_files(&world);
        let steps = match notice {
            Some(text) => steps.system(text),
            None => steps,
        };
        steps
            .person("go on")
            .write(&world.forge.join("gate.rs"))
            .write(&world.forge.join("hinge.rs"))
            .answer("Done.")
    };
    assert_eq!(close(&world, "bo", &again(Some(&wrapped)), false)?, None);
    assert!(close(&world, "bo", &again(None), false)?.is_some());
    Ok(())
}

// one file, work outside every drawer, a worker, an agent that is not registered, nobody, and a record that is not
// there: the turn closes.
#[test]
fn what_does_not_count_lets_the_turn_close() -> TestResult {
    let world = World::new()?;
    let one = Steps::new()
        .person("fix it")
        .write(&world.forge.join("gate.rs"))
        .answer("Done.");
    assert_eq!(close(&world, "bo", &one, false)?, None);
    let outside = Steps::new()
        .person("scratch")
        .write(&world.outside().join("a.txt"))
        .write(&world.outside().join("b.txt"))
        .answer("Done.");
    assert_eq!(close(&world, "bo", &outside, false)?, None);
    for agent in ["wil", "zq9"] {
        assert_eq!(
            close(&world, agent, &two_files(&world), false)?,
            None,
            "{agent}"
        );
    }
    let missing = input(&world, &world.sb.root().join("missing.jsonl"), false).to_string();
    assert_eq!(reason(&run(&world, "bo", missing.as_bytes())?)?, None);
    let nobody = world
        .sb
        .kioku(&["hook", "antigravity", "stop"])
        .dir(&world.outside())
        .stdin(
            input(&world, &world.record_path(), false)
                .to_string()
                .as_bytes(),
        )
        .run()?;
    assert_eq!(reason(&nobody)?, None);
    Ok(())
}
