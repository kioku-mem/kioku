//! The moment `pre-tool-use` of Antigravity: a terminal command is about to run, and the hook answers whether it may,
//! with the command rewritten when it holds an order of Kioku, which must carry the session of the chat and who calls.
//! It opens no house, runs no command and writes nothing: it reads the line of commands with the one reader of terminal
//! commands that the program has (and the agent and the house of its own environment, to tell the terminal who calls),
//! and every failure and every line that cannot be read is an `allow`.

use crate::hook::Outcome;
use crate::hook_antigravity::allow;
use crate::hook_antigravity_caller::{Caller, give, told};
use crate::hook_own::Work;
use crate::session::SESSION_VAR;
use crate::terminal_reader::{
    Call, Command, Role, call_of, every, feeders, feeds_an_expansion, parse, role, writes_a_file,
};
use serde_json::{Value, json};

/// The field of the input with the call to the tool.
pub(crate) const TOOL_FIELD: &str = "toolCall";
/// The name of the tool that runs a terminal command; no other name counts.
const TERMINAL_TOOL: &str = "run_command";
/// The field of the arguments with the line of commands.
const LINE_FIELD: &str = "CommandLine";

/// The orders of Kioku that write a text that the caller dictates, besides the two of the session.
const WRITING: [&str; 14] = [
    "save",
    "supersede",
    "jot",
    "note",
    "open",
    "edit",
    "describe",
    "close",
    "park",
    "reopen",
    "move",
    "stuck",
    "dispute",
    "wire",
];
/// The orders of the session that write a text that the caller dictates.
const SESSION_WRITING: [&str; 2] = ["agree", "pending"];

/// Why an order that writes a text is vetoed when the shell would change it.
const WHY_VETOED: &str = "This order has a $ or a backtick that the shell would change before Kioku gets the text (a \"$200\" becomes \"00\"). Pass that text between single quotes, or through the input, with - and <<'END' (or - < file to read a file): kioku save --drawer <id> --kind <kind> \"<title>\" - <<'END' ... END";
/// Why the order of the session is refused when it goes with something else.
const WHY_ALONE: &str =
    "Run kioku session in its own call, alone: that way it carries the session of this chat.";

/// The own work of the moment: the answer for the call to the tool that the input has, with who calls told when the hook
/// has an agent in its environment.
pub(crate) fn tool_work(work: &Work<'_>) -> Outcome {
    let line = line_of(work.fields.own.get(TOOL_FIELD));
    let caller = Caller::from_environment();
    Outcome::Made(line.map_or_else(allow, |text| {
        told(
            decide(text, work.fields.session.as_deref()),
            text,
            caller.as_ref(),
        )
    }))
}

/// The line of commands of a call to the terminal tool; `None` for any other call or any other shape.
fn line_of(call: Option<&Value>) -> Option<&str> {
    let call = call?.as_object()?;
    if call.get("name")?.as_str()? != TERMINAL_TOOL {
        return None;
    }
    call.get("args")?.as_object()?.get(LINE_FIELD)?.as_str()
}

/// The answer for a line of commands, given the session of the chat when there is a good one: a veto, a refusal that
/// asks the order of the session to go alone, the line with the session put in front (set for the order of the session,
/// given when the shell has none for any other order of Kioku), or `allow`.
fn decide(text: &str, session: Option<&str>) -> Value {
    let Ok(first_level) = parse(text, 0) else {
        return allow();
    };
    if vetoed(&first_level) {
        return json!({ "decision": "deny", "reason": WHY_VETOED });
    }
    let Some(session) = session else {
        return allow();
    };
    let Ok(all) = every(&first_level) else {
        return allow();
    };
    if !all.iter().any(holds_the_session) {
        return carry_the_session(&all, text, session);
    }
    if all
        .iter()
        .any(|command| writes_a_file(command) || role(command) == Role::Other)
    {
        return json!({ "decision": "deny", "reason": WHY_ALONE });
    }
    json!({
        "decision": "allow",
        "overwrite": { LINE_FIELD: format!("{}{text}", session_prefix(session, cfg!(windows))) },
    })
}

/// The answer for a line without an order of the session: when it holds any other order of Kioku, the line with the
/// session given to the shell in front, which leaves alone a session that the shell or the line already sets; else
/// `allow`.
fn carry_the_session(all: &[Command], text: &str, session: &str) -> Value {
    if !all.iter().any(|command| call_of(command).is_some()) {
        return allow();
    }
    json!({
        "decision": "allow",
        "overwrite": { LINE_FIELD: format!("{}{text}", give(SESSION_VAR, session)) },
    })
}

/// The shell line that sets `KIOKU_SESSION` ahead of `text`: POSIX `export` on Unix, PowerShell `$env:` on Windows.
fn session_prefix(session: &str, windows: bool) -> String {
    if windows {
        format!("$env:KIOKU_SESSION = '{session}'\n")
    } else {
        format!("export KIOKU_SESSION={session}\n")
    }
}

/// Whether the command is an order of the session.
fn holds_the_session(command: &Command) -> bool {
    call_of(command).is_some_and(|call| call.order == "session")
}

/// Whether the order writes a text that the caller dictates.
fn writes_a_text(call: &Call) -> bool {
    WRITING.contains(&call.order.as_str())
        || (call.order == "session" && SESSION_WRITING.contains(&call.next.as_str()))
}

/// Whether a command of the first level of the line is an order that writes a text, and the shell would change what
/// it gets: in its words, its here-strings, its heredocs without quotes in the delimiter, or in what feeds it through a
/// pipe.
fn vetoed(first_level: &[Command]) -> bool {
    first_level.iter().enumerate().any(|(index, command)| {
        call_of(command).is_some_and(|call| writes_a_text(&call))
            && feeds_an_expansion(command, &feeders(first_level, index))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = "chat-1_b";

    fn allowed() -> Value {
        json!({"decision": "allow"})
    }

    fn call(name: Value, args: Value) -> Value {
        Value::Object(serde_json::Map::from_iter([
            ("name".to_owned(), name),
            ("args".to_owned(), args),
        ]))
    }

    // only a call of the tool `run_command` with a text in `CommandLine` is a line of commands.
    #[test]
    fn only_the_terminal_tool_with_a_text_is_a_line() {
        let good = call(json!("run_command"), json!({"CommandLine": "ls"}));
        assert_eq!(line_of(Some(&good)), Some("ls"));
        assert_eq!(line_of(None), None);
        for bad in [
            call(json!("shell"), json!({"CommandLine": "ls"})),
            call(json!("Run_Command"), json!({"CommandLine": "ls"})),
            call(json!("run_command "), json!({"CommandLine": "ls"})),
            call(json!(5), json!({"CommandLine": "ls"})),
            call(json!("run_command"), json!(["ls"])),
            call(json!("run_command"), json!({"CommandLine": 5})),
            call(json!("run_command"), json!({"commandline": "ls"})),
            call(json!("run_command"), json!(null)),
            json!("run_command"),
            json!(null),
            json!({"args": {"CommandLine": "ls"}}),
        ] {
            assert_eq!(line_of(Some(&bad)), None, "{bad}");
        }
    }

    // the list of orders that write a text has the thirteen of the contract and the ones that the program has besides.
    #[test]
    fn the_orders_that_write_a_text_are_listed() {
        for order in [
            "save",
            "supersede",
            "jot",
            "note",
            "open",
            "edit",
            "describe",
            "close",
            "park",
            "reopen",
            "move",
            "wire",
        ] {
            assert!(WRITING.contains(&order), "{order}");
        }
        assert_eq!(WRITING.len(), 14);
        assert_eq!(SESSION_WRITING, ["agree", "pending"]);
        for order in [
            "show", "search", "list", "brief", "ladder", "take", "pin", "link", "adopt", "history",
            "health",
        ] {
            assert!(!WRITING.contains(&order), "{order}");
        }
        for command in [
            "kioku session show",
            "kioku session drop a",
            "kioku session close",
        ] {
            assert!(decide(command, None) == allowed(), "{command}");
        }
    }

    // the veto comes first, without a session; the rewrite puts the session in front byte by byte; the order of the
    // session next to anything else is asked to go alone.
    #[test]
    fn the_veto_the_rewrite_and_the_alone_answers() {
        let vetoed = decide("kioku jot \"cost $200\"", None);
        assert_eq!(vetoed["decision"], "deny");
        assert_eq!(vetoed["reason"], WHY_VETOED);
        assert_eq!(decide("kioku jot \"cost $200\"", Some(CHAT)), vetoed);
        assert_eq!(
            decide("kioku jot 'cost $200'", Some(CHAT)),
            carried("kioku jot 'cost $200'")
        );
        assert_eq!(decide("kioku jot 'cost $200'", None), allowed());
        assert_eq!(
            decide("kioku session show", Some(CHAT)),
            json!({"decision": "allow", "overwrite": {"CommandLine": format!("{}kioku session show", session_prefix(CHAT, cfg!(windows)))}})
        );
        assert_eq!(
            session_prefix(CHAT, false),
            "export KIOKU_SESSION=chat-1_b\n"
        );
        assert_eq!(
            session_prefix(CHAT, true),
            "$env:KIOKU_SESSION = 'chat-1_b'\n"
        );
        assert_eq!(decide("kioku session show", None), allowed());
        let alone = decide("kioku session show | head -3", Some(CHAT));
        assert_eq!(alone, json!({"decision": "deny", "reason": WHY_ALONE}));
        assert!(WHY_ALONE.contains("kioku session") && WHY_ALONE.contains("own call"));
        assert_eq!(decide("ls -la", Some(CHAT)), allowed());
        assert_eq!(decide("", Some(CHAT)), allowed());
    }

    /// The answer that lets `command` run with the session of the chat given to the shell when it has none.
    fn carried(command: &str) -> Value {
        json!({"decision": "allow", "overwrite": {"CommandLine": format!("{}{command}", give(SESSION_VAR, CHAT))}})
    }

    // every other order of Kioku carries the session of the chat, in the line that respects what the shell or the line
    // already says, also next to other commands and inside `$( )` and `bash -c`; without a good session, or without an
    // order of Kioku, the line is approved as it is; the veto still comes first.
    #[test]
    fn every_order_of_kioku_carries_the_session() {
        for command in [
            "kioku brief",
            "kioku show 1",
            "kioku search words --all | head -20",
            "kioku show 1 > /tmp/area.txt",
            "kioku save --drawer app --kind lesson 'T' 'body'",
            "cd /work && kioku note app-1 'done' && git status",
            "KIOKU_SESSION=other kioku brief",
            "echo \"$(kioku brief)\"",
            "bash -c 'kioku health'",
            "/usr/local/bin/kioku list --drawers",
        ] {
            assert_eq!(decide(command, Some(CHAT)), carried(command), "{command}");
            assert_eq!(decide(command, None), allowed(), "{command}");
        }
        for command in [
            "ls -la",
            "echo kioku brief",
            "ssh host kioku brief",
            "# kioku brief",
        ] {
            assert_eq!(decide(command, Some(CHAT)), allowed(), "{command}");
        }
        let vetoed = decide(
            "kioku save --drawer app --kind lesson T \"cost $200\"",
            Some(CHAT),
        );
        assert_eq!(vetoed["decision"], "deny");
        assert_eq!(vetoed["reason"], WHY_VETOED);
    }

    // the texts are ASCII, one line, and say what the contract asks them to say.
    #[test]
    fn the_fixed_texts_are_plain_and_say_how() {
        for text in [WHY_VETOED, WHY_ALONE] {
            assert!(text.is_ascii() && !text.contains('\n'), "{text}");
        }
        assert!(WHY_VETOED.contains("single quotes") && WHY_VETOED.contains("<<'END'"));
        assert!(WHY_VETOED.contains("shell would change"));
    }

    // a line that cannot be read to the end (nesting beyond the limit) is let through, with and without a session.
    #[test]
    fn a_line_that_is_too_deep_is_let_through() {
        let deep = format!("kioku session show {}", "$(".repeat(150));
        assert_eq!(decide(&deep, Some(CHAT)), allowed());
        assert_eq!(decide(&deep, None), allowed());
        let nesting = format!("{}echo{}", "$(".repeat(150), ")".repeat(150));
        assert_eq!(decide(&nesting, Some(CHAT)), allowed());
    }
}
