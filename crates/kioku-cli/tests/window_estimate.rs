//! What came after the last usage is estimated, counting more rather than less: two letters to a token, 2000 of slack
//! when anything was estimated, a flat 2000 for an image or a document, the contexts that a hook adds, the summary that
//! a compact leaves, the text the person is writing now and the batch of tools that the input of a hook carries.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use serde_json::{Value, json};
use window::{BATCH, PROMPT, Record, Res, Window, hello, letters, person, result, said};

fn warns(win: &Window, moment: &str, record: &Record, extra: Value) -> Res<bool> {
    let path = win.record(record)?;
    let mut call = win.call(moment, &path);
    call.extra = extra;
    Ok(win.answer(&call)?.warned())
}

fn after(win: &Window, used: u64, line: &Value) -> Res<bool> {
    warns(
        win,
        PROMPT,
        &Record::default().with(&said(used)).with(line),
        json!({}),
    )
}

fn with_more(letters_of: usize) -> String {
    "\u{e9}".repeat(letters_of)
}

// 300000 and 116000 letters is 58000 and 2000 of slack: it reaches the 360000 that warns; with two letters less it does
// not.
#[test]
fn two_letters_make_a_token_and_the_slack_is_2000() -> Res<()> {
    let win = Window::new()?;
    assert!(after(&win, 300_000, &result("t1", &letters(116_000)))?);
    assert!(!after(&win, 300_000, &result("t1", &letters(115_998)))?);
    assert!(after(&win, 358_000, &hello())?);
    assert!(!warns(
        &win,
        PROMPT,
        &Record::default().with(&said(358_000)),
        json!({})
    )?);
    assert!(after(&win, 300_000, &person(&letters(116_000)))?);
    Ok(())
}

// the letters of several blocks of text are added, and a letter is a character and not a byte.
#[test]
fn the_blocks_add_up_and_a_letter_is_not_a_byte() -> Res<()> {
    let win = Window::new()?;
    let blocks = |each: usize| {
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1",
            "content": [{"type": "text", "text": letters(each)}, {"type": "text", "text": letters(each)}]}]}})
    };
    assert!(after(&win, 300_000, &blocks(58_000))?);
    assert!(!after(&win, 300_000, &blocks(57_998))?);
    assert!(after(&win, 300_000, &result("t1", &with_more(116_000)))?);
    assert!(!after(&win, 300_000, &result("t1", &with_more(115_998)))?);
    Ok(())
}

// an image or a document is worth 2000 and not the letters of its base64, wherever it is; a text that holds base64 is
// counted by its letters.
#[test]
fn an_image_or_a_document_counts_two_thousand() -> Res<()> {
    let win = Window::new()?;
    for kind in ["image", "document"] {
        let block = |size: usize| {
            json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1",
                "content": [{"type": kind, "source": {"type": "base64", "data": letters(size)}}]}]}})
        };
        assert!(!after(&win, 300_000, &block(2_000_000))?, "{kind}");
        assert!(after(&win, 358_000, &block(2_000_000))?, "{kind}");
        assert!(!after(&win, 355_999, &block(2_000_000))?, "{kind}");
    }
    assert!(after(&win, 340_000, &result("t1", &letters(40_000)))?);
    Ok(())
}

// what is of a subagent and what the model does not read again is not counted; what a hook injects is, for each type that
// reaches the model and each of the fields that are read.
#[test]
fn only_what_the_model_reads_is_counted() -> Res<()> {
    let win = Window::new()?;
    let mut side = result("t1", &letters(100_000));
    side["isSidechain"] = Value::Bool(true);
    assert!(!after(&win, 359_000, &side)?);
    assert!(after(&win, 359_000, &result("t1", &letters(100_000)))?);
    let attach = |kind: &str, field: &str| json!({"type": "attachment", "attachment": {"type": kind, field: letters(116_000)}});
    for kind in [
        "hook_additional_context",
        "hook_success",
        "hook_blocking_error",
        "queued_command",
        "edited_text_file",
        "total_tokens_reminder",
        "silent_turn_reminder",
    ] {
        assert!(after(&win, 300_000, &attach(kind, "content"))?, "{kind}");
    }
    for field in ["content", "text", "prompt", "snippet", "stdout"] {
        assert!(
            after(&win, 300_000, &attach("hook_additional_context", field))?,
            "{field}"
        );
    }
    let listed = json!({"type": "attachment", "attachment": {"type": "hook_additional_context", "content": [letters(130_000)]}});
    assert!(after(&win, 300_000, &listed)?);
    assert!(!after(&win, 300_000, &attach("todo_reminder", "content"))?);
    let snapshot = json!({"type": "attachment", "attachment": {"type": "prompt_snapshot", "systemPrompt": letters(300_000)}});
    assert!(!after(&win, 300_000, &snapshot)?);
    let mut system = json!({"type": "system", "subtype": "info"});
    system["content"] = Value::String(letters(300_000));
    assert!(!after(&win, 300_000, &system)?);
    Ok(())
}

// after a compact the summary that it left is what is used, and it counts as much as any text.
#[test]
fn after_a_compact_the_summary_counts() -> Res<()> {
    let win = Window::new()?;
    let summary = |size: usize| {
        let mut line = person(&letters(size));
        line["isCompactSummary"] = Value::Bool(true);
        line
    };
    let record = |size: usize| {
        Record::default()
            .with(&said(395_000))
            .with(&window::cut("auto", json!(999_000)))
            .with(&summary(size))
    };
    assert!(warns(&win, PROMPT, &record(716_000), json!({}))?);
    assert!(!warns(&win, PROMPT, &record(715_996), json!({}))?);
    Ok(())
}

// the prompt of the input of the moment that runs when the person writes is not in the record yet: its letters are
// added, also when the record has it already; the moment after a batch does not read it; what is not a text counts zero.
#[test]
fn the_prompt_of_the_input_is_counted_by_the_moment_of_the_person() -> Res<()> {
    let win = Window::new()?;
    let base = Record::default().with(&said(300_000));
    let prompt = |text: String| json!({"prompt": text});
    assert!(warns(&win, PROMPT, &base, prompt(letters(116_000)))?);
    assert!(!warns(&win, PROMPT, &base, prompt(letters(115_998)))?);
    assert!(warns(&win, PROMPT, &base, prompt(with_more(116_000)))?);
    assert!(!warns(&win, BATCH, &base, prompt(letters(116_000)))?);
    assert!(!warns(&win, PROMPT, &base, json!({"prompt": 5}))?);
    let twice = Record::default()
        .with(&said(300_000))
        .with(&person(&letters(58_000)));
    assert!(warns(&win, PROMPT, &twice, prompt(letters(58_000)))?);
    Ok(())
}

fn batch(id: Option<&str>, response: Value) -> Value {
    let mut call = serde_json::Map::new();
    call.insert("tool_name".to_owned(), json!("Read"));
    call.insert("tool_input".to_owned(), json!({}));
    call.insert("tool_response".to_owned(), response);
    if let Some(id) = id {
        call.insert("tool_use_id".to_owned(), json!(id));
    }
    json!({"tool_calls": [call]})
}

// the batch of the input adds the answers that the record may not have yet, once for each call: the one that the record
// has under its id is not counted again, one with another id, with no id or with an id that is empty is.
#[test]
fn a_batch_is_added_once_for_each_call() -> Res<()> {
    let win = Window::new()?;
    let bare = Record::default().with(&said(300_000));
    let held = Record::default()
        .with(&said(300_000))
        .with(&result("t1", &letters(80_000)));
    let big = || Value::String(letters(116_000));
    assert!(warns(&win, BATCH, &bare, batch(Some("t9"), big()))?);
    assert!(!warns(
        &win,
        BATCH,
        &bare,
        batch(Some("t9"), Value::String(letters(115_998)))
    )?);
    let eighty = || Value::String(letters(80_000));
    assert!(!warns(&win, BATCH, &held, batch(Some("t1"), eighty()))?);
    assert!(warns(&win, BATCH, &held, batch(Some("t2"), eighty()))?);
    assert!(warns(&win, BATCH, &held, batch(None, eighty()))?);
    assert!(warns(&win, BATCH, &held, batch(Some(""), eighty()))?);
    assert!(!warns(&win, PROMPT, &bare, batch(Some("t9"), big()))?);
    Ok(())
}

// the answer of a tool as an object counts all its texts, a document of another form counts, and a batch of any other
// shape is skipped without stopping anything.
#[test]
fn the_answers_of_a_batch_are_counted_in_each_form() -> Res<()> {
    let win = Window::new()?;
    let bare = Record::default().with(&said(300_000));
    let out = |size: usize| json!({"stdout": letters(size), "stderr": ""});
    assert!(warns(&win, BATCH, &bare, batch(Some("t3"), out(116_000)))?);
    assert!(!warns(&win, BATCH, &bare, batch(Some("t3"), out(115_998)))?);
    let file = json!({"type": "pdf", "file": {"base64": letters(116_000)}});
    assert!(warns(&win, BATCH, &bare, batch(Some("t4"), file))?);
    let doc = |size: usize| json!([{"type": "document", "source": {"type": "base64", "data": letters(size)}}]);
    let near = Record::default().with(&said(356_000));
    assert!(warns(&win, BATCH, &near, batch(Some("t5"), doc(800_000)))?);
    let short = Record::default().with(&said(355_999));
    assert!(!warns(
        &win,
        BATCH,
        &short,
        batch(Some("t5"), doc(800_000))
    )?);
    for odd in [
        json!({"tool_calls": 5}),
        json!({"tool_calls": "x"}),
        json!({"tool_calls": [1, "x", null, [], {"tool_use_id": 7}]}),
        json!({"tool_calls": null}),
    ] {
        let full = Record::default().with(&said(370_000));
        let low = Record::default().with(&said(100_000));
        assert!(warns(&win, BATCH, &full, odd.clone())?, "{odd}");
        assert!(!warns(&win, BATCH, &low, odd.clone())?, "{odd}");
    }
    Ok(())
}

// only a block of the type `tool_result` holds the id of a call that the record has: another block that carries a
// `tool_use_id` does not make the batch skip the answer of that id, and a result with that id does.
#[test]
fn only_a_tool_result_holds_the_id_of_a_call() -> Res<()> {
    let win = Window::new()?;
    let big = || Value::String(letters(116_000));
    for block in [
        json!({"type": "text", "text": "x", "tool_use_id": "t1"}),
        json!({"type": "tool_use", "id": "t1", "name": "Read", "input": {}, "tool_use_id": "t1"}),
        json!({"tool_use_id": "t1"}),
    ] {
        let line = json!({"type": "user", "message": {"role": "user", "content": [block]}});
        let record = Record::default().with(&said(300_000)).with(&line);
        assert!(
            warns(&win, BATCH, &record, batch(Some("t1"), big()))?,
            "{line}"
        );
    }
    let held = Record::default()
        .with(&said(300_000))
        .with(&result("t1", "x"));
    assert!(!warns(&win, BATCH, &held, batch(Some("t1"), big()))?);
    Ok(())
}
