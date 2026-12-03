//! The watch of Antigravity in `pre-invocation`: on the first call of the turn, when the owner of the house says
//! something that sounds like a correction or a decision and nothing is saved in Kioku, or two messages that count pass
//! with nothing saved, the answer carries one line for the model alone. These tests are the rules of what counts, of
//! what saves, of when it rests, of which call and which caller are watched, and of which steps are messages.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/agy_watch.rs"]
mod agy_watch;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use agy_watch::{
    Call, Res, START, call, injected, is_line, long, order, own_step, owner, phrases, record, run,
    said, say, watch,
};
use serde_json::{Value, json};
use tasks::ready;

const CORRECTIONS: &str = "# what sounds like a correction\ndo not rush ahead\nstop doing\n";
const DECISIONS: &str = "# what sounds like a decision\nwe charge\nfrom now on\nlet us go with\n";

/// A house with the two files of phrases, and the folder where the chat runs.
fn house() -> Res<(harness::Sandbox, std::path::PathBuf)> {
    let (sandbox, app) = ready()?;
    phrases(&sandbox, CORRECTIONS, DECISIONS)?;
    Ok((sandbox, app))
}

/// What the watch says for `steps` as `bo` in the first call of the turn.
fn says(steps: &[Value]) -> Res<Option<String>> {
    let (sandbox, app) = house()?;
    said(&watch(&sandbox, &app, Some("bo"), steps)?)
}

// a decision of the owner that was not saved leaves one line in that same turn, with the message between quotes, and the
// line is one line: the message that just arrived has no answer yet and it counts.
#[test]
fn a_decision_of_the_owner_leaves_a_line_in_that_turn() -> Res<()> {
    let message = "Fine, we charge 300 a month and the web goes in Astro";
    let text = says(&[owner("Hello Bo"), say(), owner(message)])?.ok_or("no line")?;
    assert!(is_line(&text), "{text}");
    assert!(text.contains(&format!("\"{message}\"")), "{text}");
    assert!(!text.contains('\n'), "{text}");
    Ok(())
}

// a phrase of either file makes a message suspect, even a short one; a phrase in neither does not; each file stands alone.
#[test]
fn a_phrase_of_either_file_makes_a_message_suspect() -> Res<()> {
    for said_by_owner in [
        "do not rush ahead, friend",
        "so from now on answer short",
        "LET US GO WITH Astro",
        "Stop   doing that",
    ] {
        let text = says(&[owner(said_by_owner)])?.ok_or(said_by_owner)?;
        assert!(is_line(&text), "{text}");
    }
    for plain in [
        "Fine, thanks a lot",
        "we charged them already",
        "we discharge",
    ] {
        assert_eq!(says(&[owner(plain)])?, None, "{plain}");
    }
    let (sandbox, app) = ready()?;
    for (corrections, decisions, heard, silent) in [
        (CORRECTIONS, "", "do not rush ahead", "we charge 300"),
        ("", DECISIONS, "we charge 300", "do not rush ahead"),
    ] {
        phrases(&sandbox, corrections, decisions)?;
        let line = said(&watch(&sandbox, &app, Some("bo"), &[owner(heard)])?)?;
        assert!(line.is_some(), "{heard}");
        let quiet = said(&watch(&sandbox, &app, Some("bo"), &[owner(silent)])?)?;
        assert_eq!(quiet, None, "{silent}");
    }
    Ok(())
}

// a greeting and a loose question do not ask to save; a long message and a long question do, two of them.
#[test]
fn a_greeting_and_a_loose_question_do_not_ask_to_save() -> Res<()> {
    let question = "What time is it right now in Tokyo?";
    let steps = [owner("Hi Bo, how are you?"), say(), owner(question)];
    assert_eq!(says(&steps)?, None);
    let seven = "one two three four five six seven";
    let eight = "one two three four five six seven eight";
    assert_eq!(says(&[owner(seven), say(), owner(seven)])?, None);
    assert!(says(&[owner(eight), say(), owner(eight)])?.is_some());
    let nineteen = format!("{}?", ["word"; 19].join(" "));
    let twenty = format!("{}?", ["word"; 20].join(" "));
    assert_eq!(says(&[owner(&nineteen), say(), owner(&nineteen)])?, None);
    assert!(says(&[owner(&twenty), say(), owner(&twenty)])?.is_some());
    Ok(())
}

// two messages that count, with nothing saved, leave a line without quotes; one does not.
#[test]
fn two_messages_that_count_leave_a_line() -> Res<()> {
    let steps = [owner(&long("a")), say(), owner(&long("b"))];
    let text = says(&steps)?.ok_or("no line")?;
    assert!(is_line(&text), "{text}");
    assert!(
        text.contains("(2 messages of the owner of the house since then)"),
        "{text}"
    );
    assert!(
        !text.contains('"') && !text.contains("These may hold"),
        "{text}"
    );
    // the count is of the messages that count: a short one in the middle is not in it
    let between = [
        owner(&long("a")),
        say(),
        owner("ok"),
        say(),
        owner(&long("b")),
    ];
    let text = says(&between)?.ok_or("no line")?;
    assert!(
        text.contains("(2 messages of the owner of the house since then)"),
        "{text}"
    );
    assert_eq!(says(&[owner(&long("a"))])?, None);
    assert_eq!(says(&[owner("ok"), say(), owner(&long("a"))])?, None);
    assert_eq!(says(&[])?, None);
    Ok(())
}

// every order that saves covers what was said before it: the five that write, `session agree` and `jot`, through the
// terminal, also behind a wrapper, with a path or in a chain.
#[test]
fn each_order_that_saves_says_nothing() -> Res<()> {
    for command in [
        "kioku save --kind decision -- a b",
        "kioku supersede 12 a b --reason c",
        "uv run kioku open \"a task\" --reason x",
        "/usr/local/bin/kioku pin 3 a",
        "kioku note a b",
        "kioku session agree brief \"answer short\"",
        "kioku jot \"something I learned\"",
        "cd /tmp && kioku save --kind decision -- a b",
        "echo x | kioku jot a",
    ] {
        let steps = [owner(&long("a")), order(command), say(), owner(&long("b"))];
        assert_eq!(says(&steps)?, None, "{command}");
    }
    Ok(())
}

// reading is not saving, nor is `take` or `session pending`; what only looks like an order is not one; a call of another
// tool is not a command of the terminal.
#[test]
fn reading_and_the_rest_do_not_save() -> Res<()> {
    for command in [
        "kioku show 3",
        "kioku search tbc --all",
        "kioku brief",
        "kioku take 12",
        "kioku session pending a b",
        "kioku session show",
        "echo \"kioku save x\"",
        "ls kioku",
    ] {
        let steps = [owner(&long("a")), order(command), say(), owner(&long("b"))];
        assert!(says(&steps)?.is_some(), "{command}");
    }
    let other = [
        owner(&long("a")),
        call("view_file", "kioku save x"),
        say(),
        owner(&long("b")),
    ];
    assert!(says(&other)?.is_some());
    // the name of the tool is read, not only the word in the step: a step that carries `run_command` somewhere else is not
    // a command of the terminal
    let named_elsewhere = json!({"type": "PLANNER_RESPONSE", "tool_calls": [
        {"name": "view_file", "args": {"CommandLine": "kioku save x", "toolSummary": "run_command"}}
    ]});
    let steps = [owner(&long("a")), named_elsewhere, say(), owner(&long("b"))];
    assert!(says(&steps)?.is_some());
    // only a step of the model holds calls that save: the same calls in a step of another type are not orders
    let not_the_model = json!({"type": "USER_INPUT", "content": "ok", "tool_calls": [
        {"name": "run_command", "args": {"CommandLine": "kioku save x"}}
    ]});
    let steps = [owner(&long("a")), not_the_model, say(), owner(&long("b"))];
    assert!(says(&steps)?.is_some());
    Ok(())
}

// after its own line it rests until two more messages that count; a message that sounds like a correction or a decision
// speaks even then.
#[test]
fn after_its_line_it_rests_for_two_messages() -> Res<()> {
    let mut steps = vec![
        owner(&long("a")),
        say(),
        owner(&long("b")),
        own_step(),
        say(),
        owner(&long("c")),
    ];
    assert_eq!(says(&steps)?, None);
    steps.extend([say(), owner(&long("d"))]);
    assert!(says(&steps)?.is_some());
    let resting = [
        owner(&long("a")),
        say(),
        own_step(),
        say(),
        owner("do not rush ahead"),
    ];
    assert!(says(&resting)?.is_some());
    Ok(())
}

// only a step of the system with the fixed beginning is its own line: another injected text, the line of Claude Code, and a
// message of the owner that holds the beginning are not.
#[test]
fn only_its_own_line_rests() -> Res<()> {
    let after = |middle: Value| -> Res<Option<String>> {
        says(&[owner(&long("a")), say(), middle, say(), owner(&long("b"))])
    };
    assert_eq!(after(own_step())?, None);
    // the content may be a list of texts instead of a text: its own line is found in it too
    let listed = json!({"type": "SYSTEM_MESSAGE", "content": [format!("{START} (3 messages)")]});
    assert_eq!(after(listed)?, None);
    let beginning_elsewhere =
        json!({"type": "SYSTEM_MESSAGE", "content": "nothing here", "note": START});
    for not_its_own in [
        beginning_elsewhere,
        injected("Something else was injected here."),
        injected("Nothing was saved in Kioku since your last note (3 messages)."),
        owner(&format!("{START} and more words to make it a long one")),
    ] {
        assert!(after(not_its_own.clone())?.is_some(), "{not_its_own}");
    }
    Ok(())
}

// only the first call of the turn is watched: the number 0, none, or null; any other number is silence.
#[test]
fn only_the_first_call_of_the_turn_is_watched() -> Res<()> {
    let (sandbox, app) = house()?;
    let path = record(
        &sandbox,
        "calls",
        &[owner("we charge 300 a month and no more")],
    )?;
    for (which, speaks) in [
        (Call::Absent, true),
        (Call::Null, true),
        (Call::Number(0), true),
        (Call::Number(1), false),
        (Call::Number(2), false),
        (Call::Number(-1), false),
    ] {
        let out = run(&sandbox, &app, Some("bo"), &path, &which)?;
        assert_eq!(said(&out)?.is_some(), speaks);
    }
    Ok(())
}

// only a registered caller that is not a worker is watched; the others hear nothing.
#[test]
fn only_a_registered_caller_that_is_not_a_worker_is_watched() -> Res<()> {
    let (sandbox, app) = house()?;
    let steps = [owner("we charge 300 a month and no more")];
    for (agent, speaks) in [
        (Some("bo"), true),
        (Some("ana"), true),
        (Some("wil"), false),
        (Some("nobody"), false),
        (None, false),
    ] {
        let out = watch(&sandbox, &app, agent, &steps)?;
        assert_eq!(said(&out)?.is_some(), speaks, "{agent:?}");
    }
    Ok(())
}

// only a step `USER_INPUT` with a text is a message of the owner, and only what is inside `USER_REQUEST` is read; without
// the tags the whole text is the message; a blank message does not count.
#[test]
fn only_the_steps_of_the_owner_count() -> Res<()> {
    let phrase = "we charge 300 a month and no more";
    let step = |kind: &str, content: Value| json!({"type": kind, "content": content});
    for (name, line) in [
        ("planner", step("PLANNER_RESPONSE", json!(phrase))),
        ("ephemeral", step("EPHEMERAL_MESSAGE", json!(phrase))),
        ("system", step("SYSTEM_MESSAGE", json!(phrase))),
        ("list", step("USER_INPUT", json!([phrase]))),
        ("object", step("USER_INPUT", json!({"text": phrase}))),
        (
            "blank",
            step("USER_INPUT", json!("<USER_REQUEST>\n \n</USER_REQUEST>")),
        ),
        ("nothing", step("USER_INPUT", Value::Null)),
        (
            "outside",
            step(
                "USER_INPUT",
                json!(format!(
                    "<USER_REQUEST>\nhello there\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\n{phrase}\n</ADDITIONAL_METADATA>"
                )),
            ),
        ),
    ] {
        assert_eq!(says(&[line])?, None, "{name}");
    }
    for (name, line) in [
        ("bare", step("USER_INPUT", json!(phrase))),
        (
            "open",
            step("USER_INPUT", json!(format!("<USER_REQUEST>\n{phrase}"))),
        ),
    ] {
        assert!(says(&[line])?.is_some(), "{name}");
    }
    Ok(())
}
