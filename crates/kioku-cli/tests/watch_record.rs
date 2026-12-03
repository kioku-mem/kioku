//! What the watch reads in the record of the conversation: which lines are messages of the owner (written, queued while
//! the agent worked, pasted), which are not, which of them count, where the look back stops (a compact, an order that
//! saves, a line of the watch itself, forty messages) and what the batch of the input adds.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/watch.rs"]
mod watch;
#[path = "support/window.rs"]
mod window;

use serde_json::{Value, json};
use watch::{
    START, both_say, context_of, done, failed, hook_line, order, own_line, owner, pairs, phrases,
    queued, queued_text, say, side_order, sidechain,
};
use window::{BATCH, PROMPT, Res, Window, cut};

fn house() -> Res<Window> {
    let win = Window::new()?;
    phrases(&win, "do not rush ahead\nnot like that\n")?;
    Ok(win)
}

/// Whether the watch speaks: its line is in the context, alone or behind the warning of the window (a compact in the record
/// can make the window warn, which is another matter).
fn says(win: &Window, lines: &[Value]) -> Res<bool> {
    Ok(both_say(win, lines)?.is_some_and(|text| text.contains(START)))
}

// a message that the owner sent while the agent worked is an attachment `queued_command`, and it counts: with an answer
// behind it, with a text, with no `commandMode` or the one of a prompt, and with no `origin` or the one of a person.
#[test]
fn a_message_queued_in_the_middle_of_the_turn_counts() -> Res<()> {
    let win = house()?;
    for extra in [
        json!({}),
        json!({"commandMode": "prompt"}),
        json!({"origin": {"kind": "human"}}),
        json!({"commandMode": "prompt", "origin": {"kind": "human"}}),
        json!({"commandMode": null, "origin": null}),
    ] {
        let lines = [
            owner("hi"),
            say(),
            queued(&json!("do not rush ahead"), &extra),
            say(),
        ];
        let text = both_say(&win, &lines)?.ok_or("no line")?;
        assert!(text.contains("\"do not rush ahead\""), "{extra}: {text}");
    }
    Ok(())
}

// what is queued and is not the owner talking does not count: a notice of a task, another mode, another origin, a prompt
// that is not a text, an attachment of another kind.
#[test]
fn what_is_queued_and_is_not_the_owner_does_not_count() -> Res<()> {
    let win = house()?;
    for extra in [
        json!({"origin": {"kind": "task-notification"}}),
        json!({"origin": {"kind": "channel"}}),
        json!({"origin": "human"}),
        json!({"origin": {}}),
        json!({"commandMode": "bash"}),
        json!({"commandMode": "Prompt"}),
        json!({"commandMode": 5}),
    ] {
        let lines = [
            owner("hi"),
            say(),
            queued(&json!("do not rush ahead"), &extra),
            say(),
        ];
        assert!(!says(&win, &lines)?, "{extra}");
    }
    for prompt in [
        json!(["do not rush ahead"]),
        json!(null),
        json!(5),
        json!({"text": "do not rush ahead"}),
    ] {
        let lines = [owner("hi"), say(), queued(&prompt, &json!({})), say()];
        assert!(!says(&win, &lines)?, "{prompt}");
    }
    let other = json!({"type": "attachment", "attachment": {"type": "edited_text_file", "prompt": "do not rush ahead"}});
    assert!(!says(&win, &[owner("hi"), say(), other, say()])?);
    let sub = sidechain(queued_text("do not rush ahead"));
    assert!(!says(&win, &[owner("hi"), say(), sub, say()])?);
    Ok(())
}

// the text is cleaned: a pasted block gives what is inside; any other text that begins with `<` is a local command or a
// notice of the system and is not the owner talking; a blank text does not count.
#[test]
fn the_text_is_cleaned_before_it_is_judged() -> Res<()> {
    let win = house()?;
    for text in [
        "<pasted_content>do not rush ahead</pasted_content>",
        "<pasted_content id=\"3\" size=\"20\">do not rush ahead</pasted_content>",
        "  <pasted_content>do not rush ahead</pasted_content_end>  ",
        "<pasted_content>do not rush ahead",
        "<pasted_content>\ndo not rush ahead\n</pasted_content>",
    ] {
        for line in [owner(text), queued_text(text)] {
            let lines = [owner("hi"), say(), line, say()];
            let said = both_say(&win, &lines)?.ok_or(text)?;
            assert!(said.contains("\"do not rush ahead\""), "{text}: {said}");
            assert!(!said.contains("pasted_content"), "{text}: {said}");
        }
    }
    for text in [
        "<bash-input>do not rush ahead</bash-input>",
        "<system-reminder>do not rush ahead</system-reminder>",
        "<command-name>/clear</command-name> do not rush ahead",
        "<pasted_content do not rush ahead",
        "<paste>do not rush ahead</paste>",
        "   ",
        "<pasted_content>   </pasted_content>",
        "<pasted_content></pasted_content>",
    ] {
        for line in [owner(text), queued_text(text)] {
            assert!(!says(&win, &[owner("hi"), say(), line, say()])?, "{text}");
        }
    }
    Ok(())
}

// a line of the owner is the one that the close of a turn takes as the owner's: a text, or blocks with text; not a
// result of a tool, not a line of the system (`isMeta`), not a summary of a compact, not a task notice, not a subagent.
#[test]
fn only_the_lines_that_the_close_takes_for_the_owner_count() -> Res<()> {
    let win = house()?;
    let blocks = json!({"type": "user", "message": {"role": "user", "content": [
        {"type": "text", "text": "do not"}, {"type": "text", "text": "rush ahead"}]}});
    let text = both_say(&win, &[owner("hi"), say(), blocks, say()])?.ok_or("no line")?;
    assert!(text.contains("\"do not rush ahead\""), "{text}");
    let results = json!({"type": "user", "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": "t", "content": "do not rush ahead"}]}});
    let meta = json!({"type": "user", "isMeta": true, "message": {"role": "user", "content": "do not rush ahead"}});
    let summary = json!({"type": "user", "isCompactSummary": true, "message": {"role": "user", "content": "do not rush ahead"}});
    let notice = json!({"type": "user", "origin": {"kind": "task-notification"}, "message": {"role": "user", "content": "do not rush ahead"}});
    let images = json!({"type": "user", "message": {"role": "user", "content": [{"type": "image", "source": {}}]}});
    let side = sidechain(owner("do not rush ahead"));
    for line in [results, meta, summary, notice, images, side] {
        let shown = line.to_string();
        assert!(!says(&win, &[owner("hi"), say(), line, say()])?, "{shown}");
    }
    Ok(())
}

// a message counts only when a line of the agent that is not a subagent's is behind it: at the end of the record, or
// with only a subagent behind it, it has not had its turn.
#[test]
fn a_message_counts_only_with_an_answer_of_the_agent_behind_it() -> Res<()> {
    let win = house()?;
    assert!(!says(
        &win,
        &[owner("hi"), say(), owner("do not rush ahead")]
    )?);
    assert!(!says(
        &win,
        &[owner("hi"), say(), queued_text("do not rush ahead")]
    )?);
    assert!(!says(
        &win,
        &[
            owner("hi"),
            say(),
            owner("do not rush ahead"),
            sidechain(say())
        ]
    )?);
    assert!(!says(&win, &[owner("do not rush ahead"), done("t0")])?);
    assert!(says(&win, &[owner("do not rush ahead"), say()])?);
    assert!(says(
        &win,
        &[owner("do not rush ahead"), order("t1", "ls"), done("t1")]
    )?);
    Ok(())
}

// a compact cuts the look back: what the owner said before it is not counted; what came after it is.
#[test]
fn a_compact_cuts_the_look_back() -> Res<()> {
    let win = house()?;
    let lines = [
        owner("do not rush ahead"),
        say(),
        cut("auto", json!(1000)),
        owner("go on"),
        say(),
    ];
    assert!(!says(&win, &lines)?);
    let lines = [
        owner("hi"),
        say(),
        cut("manual", json!(1000)),
        owner("not like that"),
        say(),
    ];
    assert!(says(&win, &lines)?);
    let mut lines = pairs(20, "old");
    lines.push(cut("auto", json!(1000)));
    lines.extend(pairs(3, "new"));
    assert!(!says(&win, &lines)?);
    Ok(())
}

// an order that saves covers what is behind it and nothing in front of it: the messages after it are counted, and with
// fifteen of them the line comes back; a subagent that saves covers nothing.
#[test]
fn an_order_that_saves_is_where_the_look_back_stops() -> Res<()> {
    let win = house()?;
    let mut lines = pairs(12, "before");
    lines.push(order("s1", "kioku save --kind decision -- a b"));
    lines.push(done("s1"));
    lines.push(say());
    lines.extend(pairs(10, "after"));
    assert!(!says(&win, &lines)?);
    let mut lines = pairs(20, "before");
    lines.push(order("s1", "kioku note a b"));
    lines.push(say());
    lines.extend(pairs(15, "after"));
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(
        text.starts_with(&format!("{START} (15 messages ")),
        "{text}"
    );
    let lines = [
        owner("do not rush ahead"),
        say(),
        side_order("s1", "kioku save --kind decision -- a b"),
        say(),
    ];
    assert!(says(&win, &lines)?);
    let lines = [
        owner("do not rush ahead"),
        order("s1", "kioku save --kind decision -- a b"),
        say(),
    ];
    assert!(!says(&win, &lines)?);
    Ok(())
}

// the look back stops at forty messages: the line says forty and does not quote the forty-first.
#[test]
fn the_look_back_counts_at_most_forty_messages() -> Res<()> {
    let win = house()?;
    let mut lines = vec![owner("do not rush ahead, the oldest"), say()];
    lines.extend(pairs(40, "newer"));
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(
        text.starts_with(&format!("{START} (40 messages ")),
        "{text}"
    );
    assert!(!text.contains("the oldest"), "{text}");
    let mut lines = vec![owner("do not rush ahead, the oldest"), say()];
    lines.extend(pairs(39, "newer"));
    let text = both_say(&win, &lines)?.ok_or("no line")?;
    assert!(
        text.starts_with(&format!("{START} (40 messages ")),
        "{text}"
    );
    assert!(text.contains("the oldest"), "{text}");
    Ok(())
}

// a line of the watch itself ends the look back, in either of its two events, with its text as a text or as a list of
// texts; a line of another event, of another kind or without the fixed beginning does not.
#[test]
fn a_line_of_the_watch_ends_the_look_back() -> Res<()> {
    let win = house()?;
    for event in ["UserPromptSubmit", "PostToolBatch"] {
        for content in [
            json!(format!("{START} (3 messages)")),
            json!(["x", format!("{START} (3 messages)")]),
        ] {
            let mut lines = vec![owner("not like that"), say(), hook_line(event, &content)];
            lines.extend(pairs(5, "after"));
            assert!(!says(&win, &lines)?, "{event} {content}");
        }
    }
    for line in [
        hook_line("Stop", &json!(format!("{START} (3 messages)"))),
        hook_line(
            "UserPromptSubmit",
            &json!("Little room is left before the context compacts."),
        ),
        hook_line("UserPromptSubmit", &json!(5)),
        hook_line("UserPromptSubmit", &json!(["a", "b"])),
        // a line of another kind of attachment, which the first look at its words lets through because it says "user"
        json!({"type": "attachment", "note": "user", "attachment": {"type": "hook_success", "hookEvent": "UserPromptSubmit", "content": [START]}}),
        json!({"type": "attachment", "attachment": {"type": "hook_success", "hookEvent": "UserPromptSubmit", "content": START}}),
        sidechain(own_line("UserPromptSubmit")),
    ] {
        let lines = [
            owner("not like that"),
            say(),
            line.clone(),
            owner("go on"),
            say(),
        ];
        assert!(says(&win, &lines)?, "{line}");
    }
    Ok(())
}

// after a line of the watch the look rests: with fewer than five messages since then it says nothing even if one sounds
// like a correction; with five it speaks again, and with fifteen without a correction as well.
#[test]
fn after_its_line_the_watch_rests_for_five_messages() -> Res<()> {
    let win = house()?;
    let after = |n: usize, last: &str| {
        let mut lines = vec![owner("old"), say(), own_line("UserPromptSubmit")];
        lines.extend(pairs(n, "later"));
        lines.push(owner(last));
        lines.push(say());
        lines
    };
    assert!(!says(&win, &after(0, "not like that"))?);
    assert!(!says(&win, &after(3, "not like that"))?);
    assert!(says(&win, &after(4, "not like that"))?);
    assert!(!says(&win, &after(4, "plain"))?);
    assert!(!says(&win, &after(13, "plain"))?);
    let text = both_say(&win, &after(14, "plain"))?.ok_or("no line")?;
    assert!(
        text.starts_with(&format!("{START} (15 messages ")),
        "{text}"
    );
    Ok(())
}

// the lines of the record that are broken, or nest more than 100 levels, are skipped and the rest is read.
#[test]
fn a_broken_line_is_skipped() -> Res<()> {
    let win = house()?;
    let deep = format!(
        "{{\"type\":\"user\",\"x\":{}1{}}}",
        "[".repeat(101),
        "]".repeat(101)
    );
    let record = window::Record::default()
        .with(&owner("hi"))
        .with(&say())
        .with(&owner("do not rush ahead"))
        .raw("this is not json")
        .raw("[1, 2]")
        .raw(&deep)
        .raw("{\"type\":\"user\"")
        .with(&say());
    let path = win.record(&record)?;
    for moment in [PROMPT, BATCH] {
        let call = win.call(moment, &path);
        assert!(win.answer(&call)?.warned(), "{moment}");
    }
    Ok(())
}

// a line of more than 2 MiB is not read by the watch: a message of that size is not counted, one of exactly 2 MiB is.
#[test]
fn a_line_of_more_than_two_mebibytes_is_not_read() -> Res<()> {
    let win = house()?;
    let base = owner("do not rush ahead ").to_string().len();
    for (size, speaks) in [(2_097_152_usize, true), (2_097_153, false)] {
        let text = format!("do not rush ahead {}", "x".repeat(size - base));
        let line = owner(&text);
        assert_eq!(line.to_string().len(), size);
        let spoke = both_say(&win, &[owner("hi"), say(), line, say()])?;
        assert_eq!(spoke.is_some(), speaks, "{size}");
    }
    Ok(())
}

// the batch of the input counts: an order that saves in `tool_calls`, of the terminal or of the plug-in, covers the
// correction in `post-tool-batch` because the record may be late; the moment of the person does not read `tool_calls`.
#[test]
fn an_order_in_the_batch_of_the_input_covers_the_correction() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&[owner("do not rush ahead"), say()]))?;
    for calls in [
        json!([{"tool_name": "Bash", "tool_input": {"command": "kioku save --kind decision -- a b"}, "tool_use_id": "t9", "tool_response": "ok"}]),
        json!([{"tool_name": "Bash", "tool_input": {"command": "kioku session agree k text"}, "tool_use_id": "t9", "tool_response": "ok"}]),
        json!([{"tool_name": "Read", "tool_input": {}, "tool_use_id": "t8", "tool_response": "x"},
               {"tool_name": "Bash", "tool_input": {"command": "cd /tmp && kioku note a b"}, "tool_use_id": "t9", "tool_response": "ok"}]),
        json!([{"tool_name": "mcp__house__kioku", "tool_input": {"args": ["supersede", "1", "a", "b"]}, "tool_use_id": "t9", "tool_response": "ok"}]),
    ] {
        let mut batch = win.call(BATCH, &path);
        batch.extra = json!({"tool_calls": calls});
        assert!(!win.answer(&batch)?.warned(), "{calls}");
        let mut prompt = win.call(PROMPT, &path);
        prompt.extra = json!({"tool_calls": calls});
        assert!(win.answer(&prompt)?.warned(), "{calls}");
    }
    Ok(())
}

// what the batch holds and does not save, or holds in a form that cannot be read, covers nothing and brings nothing down.
#[test]
fn a_batch_that_saves_nothing_or_cannot_be_read_covers_nothing() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&[owner("do not rush ahead"), say()]))?;
    for calls in [
        json!([{"tool_name": "Bash", "tool_input": {"command": "kioku show 3"}, "tool_use_id": "t9", "tool_response": "ok"}]),
        json!([{"tool_name": "Bash", "tool_input": {"command": "echo kioku save a b"}, "tool_use_id": "t9", "tool_response": "ok"}]),
        json!([{"tool_name": "Read", "tool_input": {"command": "kioku save a b"}, "tool_use_id": "t9", "tool_response": "ok"}]),
        json!([{"tool_name": "Bash", "tool_input": {}, "tool_use_id": "t9"}]),
        json!([{"tool_name": "Bash", "tool_input": {"command": 5}, "tool_use_id": "t9"}]),
        json!([{"tool_name": "Bash", "tool_input": "kioku save a b", "tool_use_id": "t9"}]),
        json!([{"tool_name": "mcp__house__kioku", "tool_input": {"args": "save"}, "tool_use_id": "t9"}]),
        json!([5, "x", null, ["kioku save a b"]]),
        json!("kioku save a b"),
        json!({"tool_name": "Bash", "tool_input": {"command": "kioku save a b"}}),
        json!(null),
    ] {
        let mut batch = win.call(BATCH, &path);
        batch.extra = json!({"tool_calls": calls});
        assert!(win.answer(&batch)?.warned(), "{calls}");
    }
    Ok(())
}

// a call of the batch that the record already holds as failed did not happen, and so covers nothing.
#[test]
fn a_call_of_the_batch_that_failed_in_the_record_covers_nothing() -> Res<()> {
    let win = house()?;
    let lines = [
        owner("do not rush ahead"),
        order("t9", "kioku save a b"),
        failed("t9"),
        say(),
    ];
    let path = win.record(&watch::record_of(&lines))?;
    let mut batch = win.call(BATCH, &path);
    batch.extra = json!({"tool_calls": [{"tool_name": "Bash", "tool_input": {"command": "kioku save a b"}, "tool_use_id": "t9", "tool_response": "x"}]});
    assert!(win.answer(&batch)?.warned());
    batch.extra = json!({"tool_calls": [{"tool_name": "Bash", "tool_input": {"command": "kioku save a b"}, "tool_use_id": "t10", "tool_response": "x"}]});
    assert!(!win.answer(&batch)?.warned());
    assert!(context_of(&win, PROMPT, &lines)?.is_some());
    Ok(())
}
