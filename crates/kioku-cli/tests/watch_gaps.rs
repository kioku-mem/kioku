//! The gaps that the review of the watch of Claude Code found and that still hold now that the house says what was
//! written, each with the case that showed it: a message with several blocks of text, the lines of more than 2 MiB, a huge
//! command in the batch, the file of phrases with a mark of order or with other line ends, and a queued message that is
//! meta.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/watch.rs"]
mod watch;
#[path = "support/window.rs"]
mod window;

use serde_json::{Value, json};
use watch::{
    START, both_say, context_of, done, owner, pairs, phrases, phrases_bytes, queued_text,
    record_of, say, sidechain,
};
use window::{BATCH, PROMPT, Res, Window, said};

const OWNER_WARNING: &str = "Little room is left before the context compacts.";
/// Over 2 MiB, the most of a line that the watch reads.
const BIG: usize = 2_097_152 + 100;

fn house() -> Res<Window> {
    let win = Window::new()?;
    phrases(&win, "do not rush ahead\nnot like that\n")?;
    Ok(win)
}

/// A line of the owner with these blocks of text.
fn blocks(texts: &[&str]) -> Value {
    let list: Vec<Value> = texts
        .iter()
        .map(|text| json!({"type": "text", "text": text}))
        .collect();
    json!({"type": "user", "message": {"role": "user", "content": list}})
}

/// A line of the agent with the calls `calls`, each one `(id, tool, input)`.
fn calling(calls: &[(&str, &str, Value)]) -> Value {
    let list: Vec<Value> = calls
        .iter()
        .map(
            |(id, tool, input)| json!({"type": "tool_use", "id": id, "name": tool, "input": input}),
        )
        .collect();
    json!({"type": "assistant", "isSidechain": false, "message": {"role": "assistant", "content": list}})
}

// gap 1: each block of text is judged alone. A block that is not the owner (a notice of the system) is dropped, and the
// message is what is left of the blocks of the owner.
#[test]
fn a_block_of_the_system_in_front_does_not_hide_the_correction() -> Res<()> {
    let win = house()?;
    let lines = [
        owner("hello"),
        say(),
        blocks(&[
            "<ide_opened_file>The user opened /tmp/a.rs</ide_opened_file>",
            "do not rush ahead please",
        ]),
        say(),
    ];
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(text.contains("\"do not rush ahead please\""), "{text}");
    assert!(!text.contains("ide_opened_file"), "{text}");
    Ok(())
}

// gap 1: a block of the system behind the words of the owner is not the owner, and its text is never quoted.
#[test]
fn a_block_of_the_system_behind_is_not_the_owner() -> Res<()> {
    let win = house()?;
    let behind = blocks(&[
        "fine, go ahead",
        "<system-reminder>do not rush ahead</system-reminder>",
    ]);
    let lines = [owner("hello"), say(), behind.clone(), say()];
    assert_eq!(both_say(&win, &lines)?, None);
    let lines = [owner("do not rush ahead"), say(), behind, say()];
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(text.contains("\"do not rush ahead\""), "{text}");
    assert!(!text.contains("system-reminder"), "{text}");
    assert!(!text.contains("fine, go ahead"), "{text}");
    let mut many = Vec::new();
    for _ in 0..15 {
        many.push(blocks(&[
            "<system-reminder>a</system-reminder>",
            "<x>b</x>",
        ]));
        many.push(say());
    }
    assert_eq!(both_say(&win, &many)?, None);
    Ok(())
}

// gap 1: the blocks of the owner are joined with a blank, and a pasted block gives what is inside.
#[test]
fn the_blocks_of_the_owner_are_joined_with_a_blank() -> Res<()> {
    let win = house()?;
    for texts in [
        vec!["do not rush", "ahead"],
        vec!["<pasted_content>do not rush ahead</pasted_content>", "ok"],
        vec!["<x>a</x>", "do not rush", "<y>b</y>", "ahead"],
    ] {
        let lines = [owner("hello"), say(), blocks(&texts), say()];
        let text = both_say(&win, &lines)?.ok_or("no line")?;
        assert!(text.contains("\"do not rush ahead"), "{texts:?}: {text}");
        assert!(!text.contains("pasted_content"), "{texts:?}: {text}");
    }
    Ok(())
}

// gap 1: only the blocks of type `text` are the owner's words: a block of another type that happens to carry a `text` is not.
#[test]
fn only_the_blocks_of_text_are_the_words_of_the_owner() -> Res<()> {
    let win = house()?;
    let line = json!({"type": "user", "message": {"role": "user", "content": [
        {"type": "image", "text": "do not rush ahead"},
        {"type": "text", "text": "fine, go on"}
    ]}});
    assert_eq!(both_say(&win, &[owner("hi"), say(), line, say()])?, None);
    Ok(())
}

// gap 2: a line of the agent of more than 2 MiB is still an answer: the message before it had its turn. A line of a
// subagent is not.
#[test]
fn a_huge_line_of_the_agent_is_an_answer() -> Res<()> {
    let win = house()?;
    let big = "X".repeat(BIG);
    let write = calling(&[(
        "t_w",
        "Write",
        json!({"file_path": "/tmp/f", "content": big}),
    )]);
    let lines = [owner("do not rush ahead"), write.clone(), done("t_w")];
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(text.starts_with(START), "{text}");
    let lines = [owner("do not rush ahead"), sidechain(write), done("t_w")];
    assert_eq!(both_say(&win, &lines)?, None);
    Ok(())
}

// gap 3: a huge command with the word `kioku` in the batch does not cost the warning of the window: the warning of a
// nearly full window comes out, and the line of the watch does not, as it never goes after a batch.
#[test]
fn a_huge_command_in_the_batch_does_not_cost_the_warning() -> Res<()> {
    let win = house()?;
    let command = format!("echo kioku {}", "$(a) ".repeat(600_000));
    let lines = [
        owner("hi"),
        say(),
        owner("do not rush ahead"),
        said(380_000),
    ];
    let path = win.record(&record_of(&lines))?;
    let mut call = win.call(BATCH, &path);
    call.extra = json!({"tool_calls": [
        {"tool_name": "Bash", "tool_input": {"command": command}, "tool_use_id": "t9", "tool_response": "ok"}
    ]});
    call.env = vec![("KIOKU_HOOK_DEADLINE".to_owned(), "2".to_owned())];
    let text = win.answer(&call)?.context.ok_or("nothing said")?;
    assert!(text.starts_with(OWNER_WARNING), "{text}");
    assert!(!text.contains(START), "{text}");
    Ok(())
}

// gap 5: the file of phrases loses the mark of order of UTF-8 at its beginning, and its lines end with `\n`, `\r\n` or
// `\r`; a mark that is not at the beginning is not taken away.
#[test]
fn the_file_of_phrases_takes_a_mark_and_the_three_line_ends() -> Res<()> {
    let win = Window::new()?;
    let talk = |said: &str| both_say(&win, &[owner("hello"), say(), owner(said), say()]);
    phrases_bytes(&win, b"\xef\xbb\xbfdo not rush ahead\nnot like that\n")?;
    assert!(talk("do not rush ahead")?.is_some());
    assert!(talk("not like that")?.is_some());
    phrases_bytes(&win, b"\xef\xbb\xbf# a comment\r\ndo not rush ahead\r\n")?;
    assert!(talk("do not rush ahead")?.is_some());
    let mut old = b"do not rush ahead\rnot like that\r".to_vec();
    old.extend(b"filler words here\r".repeat(10));
    phrases_bytes(&win, &old)?;
    assert!(talk("do not rush ahead")?.is_some());
    assert!(talk("not like that")?.is_some());
    phrases_bytes(&win, b"filler\r\ndo not rush ahead\n\nnot like that\r")?;
    assert!(talk("do not rush ahead")?.is_some());
    assert!(talk("not like that")?.is_some());
    phrases_bytes(&win, b"filler\n\xef\xbb\xbfdo not rush ahead\n")?;
    assert!(talk("do not rush ahead")?.is_none());
    phrases_bytes(&win, "do not rush ahead\nnot like that\n".as_bytes())?;
    assert!(talk("fine")?.is_none());
    Ok(())
}

// gap 6: a queued message that the line marks as meta is not the owner talking; one that is not marked is.
#[test]
fn a_queued_message_that_is_meta_is_not_the_owner() -> Res<()> {
    let win = house()?;
    let marked = |meta: Value| {
        let mut line = queued_text("do not rush ahead");
        if let Some(object) = line.as_object_mut() {
            object.insert("isMeta".to_owned(), meta);
        }
        line
    };
    let said = |line: Value| both_say(&win, &[owner("hello"), say(), line, say()]);
    assert_eq!(said(marked(json!(true)))?, None);
    assert!(said(marked(json!(false)))?.is_some());
    assert!(said(marked(json!("true")))?.is_some());
    assert!(said(queued_text("do not rush ahead"))?.is_some());
    Ok(())
}

// the moment of the person speaks for a message of blocks, and the one of the batch says nothing of it.
#[test]
fn both_moments_say_the_same_for_a_message_of_blocks() -> Res<()> {
    let win = house()?;
    let lines = [
        owner("hello"),
        say(),
        blocks(&["<ide>x</ide>", "not like that"]),
        say(),
    ];
    let first = context_of(&win, PROMPT, &lines)?;
    let second = context_of(&win, BATCH, &lines)?;
    assert!(first.is_some_and(|text| text.starts_with(START)));
    assert_eq!(second, None);
    assert_eq!(both_say(&win, &pairs(3, "chat"))?, None);
    Ok(())
}
