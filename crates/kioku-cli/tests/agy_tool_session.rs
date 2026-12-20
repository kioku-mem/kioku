//! `kioku hook antigravity pre-tool-use` and the session of the chat: a line of terminal commands that holds an order
//! of the session and nothing else is approved rewritten, with the session of the chat put in front; the same order
//! next to something else is refused and asked to go in its own call; any other order of Kioku is approved with the
//! session given to the shell when the shell and the line do not set one; anything else is approved as it is.
#![cfg(unix)]

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{CHAT, decide, hook, is_allow, line, tool_input};
use harness::{Sandbox, TestResult};
use serde_json::{Value, json};
use std::process::Command;
use tasks::ready;

fn deep(levels: usize) -> String {
    format!(
        "echo {}$(kioku session show{}",
        "$(echo ".repeat(levels.saturating_sub(1)),
        ")".repeat(levels)
    )
}

/// What an approved rewritten line has to be, byte by byte.
fn rewritten(command: &str, session: &str) -> Value {
    json!({"decision": "allow", "overwrite": {"CommandLine": format!("export KIOKU_SESSION={session}\n{command}")}})
}

fn allowed() -> Value {
    json!({"decision": "allow"})
}

/// What an approved line with any other order of Kioku has to be, byte by byte: the session given when the shell has none.
fn given(command: &str, session: &str) -> Value {
    json!({"decision": "allow", "overwrite": {"CommandLine": format!("[ -n \"${{KIOKU_SESSION:-}}\" ] || export KIOKU_SESSION='{session}'\n{command}")}})
}

fn reason(answer: &Value) -> String {
    assert_eq!(answer["decision"], "deny", "{answer}");
    assert_eq!(answer.as_object().map(serde_json::Map::len), Some(2));
    answer["reason"].as_str().unwrap_or_default().to_owned()
}

// the order of the session, alone or with what may go with it, is rewritten with the session of the chat in front, also
// when it is inside `$( )`, backticks and `bash -c`, and not when it is a word of another command.
#[test]
fn the_order_of_the_session_carries_the_session_of_the_chat() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "kioku session agree breve \"answer short\"",
        "kioku session show",
        "cd /tmp && kioku session pending rev 'check the fence'",
        "/usr/local/bin/kioku session show",
        "kioku session show\nkioku session pending a \"b\"",
        "kioku session show; kioku session drop breve",
        "export X=1 && kioku session show",
        "true; kioku session show",
        ": && kioku session show",
        "FOO=1 kioku session show",
        "FOO=1 BAR=2 /usr/bin/kioku session show",
        "kioku session show < /tmp/in",
        "kioku session show 2>/dev/null",
        "kioku session show 2>/dev/null || echo none",
        "kioku session show >/dev/null 2>&1",
        "kioku session show 2>/tmp/e.txt",
        "OUT=$(kioku session show)",
        "OUT=`kioku session show`",
        "echo \"$(kioku session show)\"",
        "sh -c 'kioku session show'",
        "bash -c \"kioku session show\"",
        "kioku \\\nsession show",
        "kioku ses\\\nsion show",
        "kioku \\\n session show",
        "# it's a note\nkioku session show",
        "time kioku session show",
        "env FOO=1 kioku session show",
        "kioku session show >&2",
        "kioku session show >&-",
    ] {
        let answer = decide(&sandbox, Some(CHAT), command)?;
        assert_eq!(answer, rewritten(command, CHAT), "{command}");
    }
    assert_eq!(
        decide(&sandbox, Some("other-chat_7"), "kioku session show")?,
        rewritten("kioku session show", "other-chat_7")
    );
    Ok(())
}

// the nesting is read to 100 levels: 99 are read and 101 are not and the line is approved as it is.
#[test]
fn the_nesting_is_read_to_a_hundred_levels() -> TestResult {
    let (sandbox, _) = ready()?;
    let level_99 = deep(99);
    assert_eq!(
        decide(&sandbox, Some(CHAT), &level_99)?,
        rewritten(&level_99, CHAT)
    );
    assert_eq!(decide(&sandbox, Some(CHAT), &deep(101))?, allowed());
    Ok(())
}

// any line without an order of Kioku, any other tool and a chat without a good session are approved as they are, with
// only `decision`.
#[test]
fn everything_else_is_approved_as_it_is() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "ls -la && git status",
        "echo hello",
        "",
        "ssh host kioku session show",
        "ssh host \"kioku session show\"",
        "echo 'kioku session show'",
        "echo kioku session show",
        "# kioku session show",
        "cat <<'EOF'\nkioku session show\nEOF",
        "grep -rn kioku session /tmp",
        "xargs kioku session show",
        "eval 'kioku session show'",
        "zsh -c 'kioku session show'",
    ] {
        assert_eq!(
            decide(&sandbox, Some(CHAT), command)?,
            allowed(),
            "{command}"
        );
    }
    let long = "a".repeat(129);
    for conversation in [None, Some(""), Some("bad chat!"), Some(long.as_str())] {
        for command in ["kioku session show", "kioku brief"] {
            assert_eq!(
                decide(&sandbox, conversation, command)?,
                allowed(),
                "{conversation:?} {command}"
            );
        }
    }
    Ok(())
}

// every other order of Kioku, alone, next to other commands, sent to a file or inside `$( )` and `bash -c`, is approved
// with the session of the chat given to the shell in front of the whole line.
#[test]
fn every_other_order_of_kioku_carries_the_session() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "kioku show 1",
        "kioku brief",
        "kioku search words --all | head -20",
        "kioku show 1 > /tmp/area.txt",
        "kioku save --drawer app --kind lesson \"T\" \"body\"",
        "cd /tmp && kioku note app-1 'done' && git status",
        "OUT=$(kioku brief)",
        "bash -c 'kioku health'",
        "KIOKU_SESSION=mine kioku brief",
    ] {
        assert_eq!(
            decide(&sandbox, Some(CHAT), command)?,
            given(command, CHAT),
            "{command}"
        );
    }
    Ok(())
}

// the line given, run by `sh` as the platform runs it, gives the order the session of the chat; a session that the shell
// already has, an assignment in front of the order and an `export` in the line win over it.
#[test]
fn the_session_given_respects_what_the_shell_and_the_line_set() -> TestResult {
    let (sandbox, _) = ready()?;
    let seen =
        |command: &str, env: &[(&str, &str)]| -> Result<String, Box<dyn std::error::Error>> {
            let answer = decide(&sandbox, Some(CHAT), command)?;
            let order = answer["overwrite"]["CommandLine"]
                .as_str()
                .ok_or("the line was not rewritten")?;
            let function = "kioku() { echo \"${KIOKU_SESSION-}\"; }";
            let out = hookup::sh(
                &format!("{function}\n{order}"),
                &sandbox.outside(),
                env,
                b"",
            )?;
            assert_eq!(out.code, 0, "{out:?}");
            Ok(out.stdout.trim_end().to_owned())
        };
    assert_eq!(seen("kioku brief", &[])?, CHAT);
    assert_eq!(seen("kioku brief", &[("KIOKU_SESSION", "")])?, CHAT);
    assert_eq!(seen("kioku brief", &[("KIOKU_SESSION", "pre")])?, "pre");
    assert_eq!(seen("KIOKU_SESSION=mine kioku brief", &[])?, "mine");
    assert_eq!(seen("export KIOKU_SESSION=mine; kioku brief", &[])?, "mine");
    Ok(())
}

// only the tool `run_command` is a terminal; another tool, another case or a loose `session_id` is not.
#[test]
fn only_the_exact_terminal_tool_and_the_exact_session_field_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let run = |input: Value| -> Result<Value, Box<dyn std::error::Error>> {
        let out = hook(
            &sandbox,
            "pre-tool-use",
            None,
            &sandbox.outside(),
            input.to_string().as_bytes(),
        )?;
        line(&out)
    };
    for name in [
        "shell",
        "bash",
        "Bash",
        "RUN_COMMAND",
        "run_command_2",
        "run_command ",
        "view_file",
    ] {
        let input = json!({"conversationId": CHAT, "toolCall": {"name": name, "args": {"CommandLine": "kioku session show"}}});
        assert_eq!(run(input)?, allowed(), "{name}");
    }
    let loose = json!({"session_id": CHAT, "toolCall": {"name": "run_command", "args": {"CommandLine": "kioku session show"}}});
    assert_eq!(run(loose)?, allowed());
    let other = json!({"conversationId": CHAT, "toolCall": {"name": "run_command", "args": {"CommandLine": "kioku session show", "Cwd": "/x"}}, "session_id": "abc", "KIOKU_SESSION": "x"});
    assert_eq!(run(other)?, rewritten("kioku session show", CHAT));
    Ok(())
}

// the order of the session next to something else is refused and asked to go alone; the text says how.
#[test]
fn the_order_of_the_session_next_to_something_else_asks_to_go_alone() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "kioku session agree x \"y\" && ls -la",
        "kioku session show | head -5",
        "kioku session show > /tmp/s.txt",
        "ls && kioku session show",
        "kioku session show; git push",
        "kioku session show &> /tmp/s.txt",
        "kioku session show >> /tmp/s.txt",
        "git commit -m \"$(kioku session show)\"",
        "ls $(kioku session show)",
        "kioku session show && kioku show 1 > out.txt",
        "bash -c 'kioku session show; ls'",
        "bash -c 'kioku session show' > out.txt",
        "if true; then kioku session show; fi",
    ] {
        let text = reason(&decide(&sandbox, Some(CHAT), command)?);
        assert!(text.contains("kioku session"), "{command}: {text}");
        assert!(text.contains("own call"), "{command}: {text}");
        assert!(text.is_ascii() && !text.contains('\n'), "{text}");
    }
    Ok(())
}

// the hook opens no house, asks for no agent and writes nothing: with no house and no agent it answers the same, and
// the base is left as it was.
#[test]
fn the_hook_does_not_need_the_house_and_writes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let before = std::fs::read(sandbox.database())?;
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-tool-use"])
        .no_home()
        .dir(&sandbox.outside())
        .stdin(tool_input(Some(CHAT), "kioku session show").as_bytes())
        .run()?;
    assert_eq!(
        line(&out)?,
        rewritten("kioku session show", CHAT),
        "{out:?}"
    );
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-tool-use"])
        .home_var("")
        .dir(&sandbox.outside())
        .stdin(tool_input(Some(CHAT), "ls").as_bytes())
        .run()?;
    assert!(is_allow(&out)?, "{out:?}");
    assert_eq!(std::fs::read(sandbox.database())?, before);
    Ok(())
}

/// The order that the program is taken for in a shell: a folder with a `kioku` that is the executable.
fn bin_folder(sandbox: &Sandbox) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let bin = sandbox.root().join("bin");
    std::fs::create_dir_all(&bin)?;
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_kioku"), bin.join("kioku"))?;
    Ok(bin)
}

// the rewritten line, run as the platform runs it, works with the session of the chat and not with another one.
#[test]
fn the_rewritten_line_works_with_the_session_of_the_chat() -> TestResult {
    let (sandbox, _) = ready()?;
    let bin = bin_folder(&sandbox)?;
    let command = "kioku session agree breve \"answer short\"";
    let answer = decide(&sandbox, Some(CHAT), command)?;
    let rewritten_line = answer["overwrite"]["CommandLine"]
        .as_str()
        .ok_or("no line")?
        .to_owned();
    let done = Command::new("sh")
        .args(["-c", &rewritten_line])
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HOME", sandbox.user_home())
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", "bo")
        .current_dir(sandbox.house())
        .output()?;
    let said = String::from_utf8_lossy(&done.stdout);
    assert!(said.starts_with("noted breve | agreement"), "{said}");
    let shown = sandbox
        .kioku(&["session", "show"])
        .agent("bo")
        .session(CHAT)
        .run()?;
    assert!(
        shown.stdout.contains("- breve (agreement): answer short"),
        "{shown:?}"
    );
    let other = sandbox
        .kioku(&["session", "show"])
        .agent("bo")
        .session("another-chat")
        .run()?;
    assert!(other.stdout.contains("0 of 8"), "{other:?}");
    Ok(())
}

// the output sent to any path under `/dev/`, and not only to `/dev/null`, is not sent to a file: the order of the session
// is rewritten; a path that only has `dev` in it is a file, and the line is refused.
#[test]
fn output_to_a_device_is_not_a_file() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "kioku session show > /dev/stderr",
        "kioku session show >/dev/stdout",
        "kioku session show &> /dev/tty",
        "kioku session show >> /dev/fd/2",
    ] {
        assert_eq!(
            decide(&sandbox, Some(CHAT), command)?,
            rewritten(command, CHAT),
            "{command}"
        );
    }
    let answer = decide(&sandbox, Some(CHAT), "kioku session show > /tmp/dev/stderr")?;
    assert!(reason(&answer).contains("its own call"), "{answer}");
    Ok(())
}

// each `bash -c` or `sh -c` inside another spends a level of the nesting that the reader allows, as a substitution does:
// under 98 substitutions two strings of commands one inside the other are read, and under 99 the second one is level 101,
// the line is not read and is approved as it is.
#[test]
fn a_string_of_commands_spends_a_level_of_the_nesting() -> TestResult {
    let (sandbox, _) = ready()?;
    let under = |levels: usize, shell: &str| {
        format!(
            "echo {}$({shell} -c '{shell} -c \"kioku session show\"'{}",
            "$(echo ".repeat(levels.saturating_sub(1)),
            ")".repeat(levels)
        )
    };
    for shell in ["bash", "sh"] {
        let read = under(98, shell);
        assert_eq!(
            decide(&sandbox, Some(CHAT), &read)?,
            rewritten(&read, CHAT),
            "{read}"
        );
        let not_read = under(99, shell);
        assert_eq!(
            decide(&sandbox, Some(CHAT), &not_read)?,
            allowed(),
            "{not_read}"
        );
    }
    Ok(())
}
