//! The watch of the two moments that warn: when the owner of the house says something that sounds like a correction and
//! the agent saves nothing in Kioku, or many messages pass with nothing saved, the answer carries one line that only the
//! model reads. It does not stop, it opens no turn and it says nothing to the person.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/watch.rs"]
mod watch;
#[path = "support/window.rs"]
mod window;

use serde_json::json;
use watch::{
    START, both_say, context_of, done, failed, order, owner, pairs, phrases, plug_in, say,
};
use window::{BATCH, PROMPT, Res, Window};

const FILE: &str =
    "# the corrections of this house\ndo not rush ahead\nyou keep\nnot like that\nstop doing\n";

fn house() -> Res<Window> {
    let win = Window::new()?;
    phrases(&win, FILE)?;
    Ok(win)
}

// a correction that was not saved leaves one line, in both moments, with the words of the owner as data between quotes.
#[test]
fn a_correction_without_saving_leaves_a_line() -> Res<()> {
    let win = house()?;
    for said in [
        "you keep getting lost in the fetch calls",
        "do not rush ahead please",
        "Well, but you missed it, not like that",
        "No, stop doing that",
        "WRONG, DO NOT RUSH AHEAD",
    ] {
        let lines = [owner("hello"), say(), owner(said), say()];
        let text = both_say(&win, &lines)?.ok_or("no line")?;
        assert!(watch::is_line(&text), "{text}");
        assert!(text.contains(&format!("\"{said}\"")), "{said}: {text}");
        assert!(!text.contains('\n'), "{text}");
    }
    Ok(())
}

// every order that saves covers the correction: save, supersede, open, pin, note and session agree, through the terminal
// (also behind a wrapper, with a path or with a command of a pipe) and through the plug-in.
#[test]
fn each_order_that_saves_says_nothing() -> Res<()> {
    let win = house()?;
    for command in [
        "kioku save --kind decision -- a b",
        "kioku supersede 12 a b --reason c",
        "uv run kioku open \"a task\" --reason x",
        "/usr/local/bin/kioku pin 3 a",
        "kioku note a b",
        "kioku session agree brief \"answer short\"",
        "cd /tmp && kioku save --kind decision -- a b",
        "echo x | kioku note a b",
    ] {
        let lines = [
            owner("do not rush ahead"),
            order("t1", command),
            done("t1"),
            say(),
        ];
        assert_eq!(both_say(&win, &lines)?, None, "{command}");
    }
    for words in [
        vec!["save", "--kind", "decision", "--", "a", "b"],
        vec!["supersede", "12", "a", "b"],
        vec!["open", "a task"],
        vec!["pin", "3"],
        vec!["note", "a", "b"],
        vec!["session", "agree", "brief", "answer short"],
    ] {
        let lines = [
            owner("do not rush ahead"),
            plug_in("p1", &words),
            done("p1"),
            say(),
        ];
        assert_eq!(both_say(&win, &lines)?, None, "{words:?}");
    }
    Ok(())
}

// reading is not saving, and neither are `take`, `jot` and `session pending`; what only looks like an order is not one.
#[test]
fn reading_and_the_rest_do_not_save() -> Res<()> {
    let win = house()?;
    for command in [
        "kioku show 3",
        "kioku search words",
        "kioku brief",
        "kioku ladder",
        "kioku list",
        "kioku take some-task",
        "kioku jot a b",
        "kioku session pending key text",
        "kioku session show",
        "kioku session",
        "kioku",
        "echo kioku save a b",
        "echo \"kioku save a b\"",
        "ssh host kioku save a b",
        "# kioku save a b",
        "git status",
    ] {
        let lines = [
            owner("do not rush ahead"),
            order("t1", command),
            done("t1"),
            say(),
        ];
        let text = both_say(&win, &lines)?;
        assert!(text.is_some_and(|text| watch::is_line(&text)), "{command}");
    }
    for words in [
        vec!["show", "3"],
        vec!["take", "x"],
        vec!["jot", "a"],
        vec!["session", "pending", "k", "t"],
        vec!["session"],
        vec![],
    ] {
        let lines = [
            owner("do not rush ahead"),
            plug_in("p1", &words),
            done("p1"),
            say(),
        ];
        assert!(both_say(&win, &lines)?.is_some(), "{words:?}");
    }
    // only a tool called `mcp__<server>__kioku` is the plug-in of Kioku
    for name in [
        "mcp__house__other",
        "mcp__house__kioku_x",
        "kioku",
        "house__kioku",
    ] {
        let call = json!({"type": "assistant", "isSidechain": false, "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": "p1", "name": name, "input": {"args": ["save", "a"]}}
        ]}});
        let lines = [owner("do not rush ahead"), call, done("p1"), say()];
        assert!(both_say(&win, &lines)?.is_some(), "{name}");
    }
    Ok(())
}

// an order of a call that ended with an error did not happen, through the terminal and through the plug-in.
#[test]
fn an_order_that_ended_with_an_error_did_not_happen() -> Res<()> {
    let win = house()?;
    let lines = [
        owner("do not rush ahead"),
        order("t1", "kioku save --kind decision -- a b"),
        failed("t1"),
        say(),
    ];
    assert!(both_say(&win, &lines)?.is_some());
    let lines = [
        owner("do not rush ahead"),
        plug_in("p1", &["save", "a", "b"]),
        failed("p1"),
        say(),
    ];
    assert!(both_say(&win, &lines)?.is_some());
    let lines = [
        owner("do not rush ahead"),
        order("t1", "kioku save --kind decision -- a b"),
        failed("t1"),
        order("t2", "kioku note a b"),
        done("t2"),
        say(),
    ];
    assert!(both_say(&win, &lines)?.is_none());
    Ok(())
}

// a normal talk says nothing.
#[test]
fn a_normal_talk_says_nothing() -> Res<()> {
    let win = house()?;
    let lines = [owner("how is it going"), say(), owner("cool, go on"), say()];
    assert_eq!(both_say(&win, &lines)?, None);
    Ok(())
}

// the message that just arrived has not had its turn: the prompt of the input is never judged, and a message with no
// line of the agent behind it in the record does not count either.
#[test]
fn the_message_that_just_arrived_still_has_its_turn() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&[
        owner("all fine"),
        say(),
        owner("do not rush ahead"),
    ]))?;
    let mut call = win.call(PROMPT, &path);
    call.extra = json!({"prompt": "do not rush ahead"});
    assert!(!win.answer(&call)?.warned());
    let mut other = win.call(PROMPT, &path);
    other.extra = json!({"prompt": "you keep getting lost, not like that"});
    assert!(!win.answer(&other)?.warned());
    assert_eq!(
        context_of(&win, BATCH, &[owner("do not rush ahead")])?,
        None
    );
    Ok(())
}

// the prompt of the input is never one of the counted messages: fourteen messages in the record and a fifteenth in the
// prompt are fourteen.
#[test]
fn the_prompt_is_not_counted_among_the_messages() -> Res<()> {
    let win = Window::new()?;
    let path = win.record(&watch::record_of(&pairs(14, "talk")))?;
    let mut call = win.call(PROMPT, &path);
    call.extra = json!({"prompt": "the fifteenth"});
    assert!(!win.answer(&call)?.warned());
    Ok(())
}

// many messages with nothing saved leave a line even when none sounds like a correction, with the count in it: fifteen
// do, fourteen do not.
#[test]
fn many_messages_without_saving_leave_a_line() -> Res<()> {
    let win = Window::new()?;
    let lines = pairs(15, "chat");
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(
        text.starts_with(&format!(
            "{START} (15 messages of the owner of the house since then)."
        )),
        "{text}"
    );
    assert!(!text.contains("These may hold a correction"), "{text}");
    assert_eq!(both_say(&win, lines.get(2..).ok_or("lines")?)?, None);
    Ok(())
}

// the line is a fact and not an order, the same shape as the texts of the warning, and it is ASCII with no bar and no
// name of the variable of the house.
#[test]
fn the_line_says_facts_and_not_orders() -> Res<()> {
    let win = Window::new()?;
    let text = both_say(&win, &pairs(15, "chat"))?.ok_or("no line")?;
    let lower = text.to_lowercase();
    for word in ["mandatory", "required", "obligatory", "must"] {
        assert!(!lower.contains(word), "{word}: {text}");
    }
    for start in [
        "Tell",
        "Do not",
        "Never",
        "Please",
        "You must",
        "Make sure",
        "Remember",
        "Always",
        "Ask",
    ] {
        let begins = text
            .split(". ")
            .any(|sentence| sentence.trim_start().starts_with(start));
        assert!(!begins, "{start}: {text}");
    }
    for sentence in text.split(". ") {
        for word in sentence.split_whitespace().skip(1) {
            assert!(
                word == "Kioku" || !word.starts_with(|c: char| c.is_uppercase()),
                "{word}: {text}"
            );
        }
    }
    assert!(
        text.bytes().all(|byte| (0x20..=0x7e).contains(&byte)),
        "{text}"
    );
    assert!(!text.contains('|') && !text.contains('/') && !text.contains("KIOKU_HOME"));
    for word in [
        "kioku save",
        "kioku session agree",
        "the owner of the house",
    ] {
        assert!(text.contains(word), "{word}: {text}");
    }
    assert!(text.chars().count() < 1500, "{text}");
    Ok(())
}

// a record that does not exist does not bring anything down, and neither does a record that is not a file.
#[test]
fn a_record_that_does_not_exist_brings_nothing_down() -> Res<()> {
    let win = house()?;
    let missing = win.sandbox.root().join("nothing.jsonl");
    let call = win.call(PROMPT, &missing);
    assert!(!win.answer(&call)?.warned());
    let folder = win.call(BATCH, win.sandbox.outside().as_path());
    assert!(!win.answer(&folder)?.warned());
    Ok(())
}

// the shape of the answer: only the event and the context, with nothing for the person, in one line and with status 0;
// nothing else is ever said, no `continue`, no `decision`.
#[test]
fn the_line_goes_with_the_message_and_opens_no_turn() -> Res<()> {
    let win = house()?;
    for (moment, event) in [(PROMPT, "UserPromptSubmit"), (BATCH, "PostToolBatch")] {
        let path = win.record(&watch::record_of(&[owner("do not rush ahead"), say()]))?;
        let call = win.call(moment, &path);
        let out = win.run(&call)?;
        assert_eq!(out.code, 0);
        assert!(out.stderr.is_empty(), "{out:?}");
        let answer = window::parse(&out, event)?;
        assert!(answer.message.is_none());
        assert_eq!(
            answer.value.as_object().map(serde_json::Map::len),
            Some(1),
            "{out:?}"
        );
        for key in [
            "continue",
            "decision",
            "systemMessage",
            "reason",
            "stopReason",
        ] {
            assert!(answer.value.get(key).is_none(), "{key}");
        }
    }
    Ok(())
}
