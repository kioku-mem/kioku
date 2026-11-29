//! The input of the two moments that warn: it may be as big as 32 MiB, because a batch carries what the tools returned and
//! the prompt carries what the person pasted, and it nests at most 100 levels. A broken input says nothing and leaves no
//! mark.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use serde_json::json;
use window::{BATCH, PROMPT, Record, Res, Window, letters, said};

const CAP: usize = 33_554_432;

/// The input of `call` with a field of padding that makes it `size` bytes.
fn sized(win: &Window, call: &window::Call<'_>, size: usize) -> Vec<u8> {
    let mut text = win.input(call).to_string();
    text.pop();
    let fill = size.saturating_sub(text.len()).saturating_sub(10);
    let text = [text, format!(r#","pad":"{}"}}"#, "x".repeat(fill))].concat();
    assert_eq!(text.len(), size);
    text.into_bytes()
}

/// The input of `call` with a field that nests `levels` lists.
fn nested(win: &Window, call: &window::Call<'_>, levels: usize) -> Vec<u8> {
    let mut text = win.input(call).to_string();
    text.pop();
    let tail = format!(r#","x":{}{}}}"#, "[".repeat(levels), "]".repeat(levels));
    [text, tail].concat().into_bytes()
}

fn answered(win: &Window, call: &window::Call<'_>, bytes: &[u8], event: &str) -> Res<bool> {
    Ok(window::parse(&win.run_bytes(call, bytes)?, event)?.warned())
}

// an input of exactly 32 MiB is read; one byte more is broken, says nothing and leaves no mark; 1 MiB and a byte, which
// the moment that opens a session would not take, is read.
#[test]
fn the_input_is_as_big_as_thirty_two_mebibytes() -> Res<()> {
    let win = Window::new()?;
    let path = win.record(&Record::default().with(&said(370_000)))?;
    for (moment, event) in [(PROMPT, "UserPromptSubmit"), (BATCH, "PostToolBatch")] {
        let call = win.call(moment, &path);
        assert!(
            answered(&win, &call, &sized(&win, &call, CAP), event)?,
            "{moment}"
        );
        let call = win.call(moment, &path);
        let session = call.session.clone().ok_or("s")?;
        assert!(
            !answered(&win, &call, &sized(&win, &call, CAP + 1), event)?,
            "{moment}"
        );
        assert!(!win.mark(&session).exists(), "{moment}");
        let call = win.call(moment, &path);
        assert!(
            answered(&win, &call, &sized(&win, &call, 1_048_577), event)?,
            "{moment}"
        );
    }
    Ok(())
}

// the input nests at most 100 levels, the object on the outside counting as one: 99 and 100 are read, 101 and more are
// broken and leave no mark.
#[test]
fn the_input_nests_a_hundred_levels() -> Res<()> {
    let win = Window::new()?;
    let path = win.record(&Record::default().with(&said(370_000)))?;
    for (moment, event) in [(PROMPT, "UserPromptSubmit"), (BATCH, "PostToolBatch")] {
        for lists in [98, 99] {
            let call = win.call(moment, &path);
            assert!(
                answered(&win, &call, &nested(&win, &call, lists), event)?,
                "{moment} {lists}"
            );
        }
        for lists in [100, 999, 4_999] {
            let call = win.call(moment, &path);
            let session = call.session.clone().ok_or("s")?;
            assert!(
                !answered(&win, &call, &nested(&win, &call, lists), event)?,
                "{moment} {lists}"
            );
            assert!(!win.mark(&session).exists());
        }
    }
    Ok(())
}

// what makes a context fill at once is counted: an image of 3 MiB in a batch is worth 2000 and the slack, and a prompt of
// 2 MiB is read and counted.
#[test]
fn a_big_image_and_a_big_prompt_are_counted() -> Res<()> {
    let win = Window::new()?;
    let image = |size: usize| {
        json!({"tool_calls": [{"tool_use_id": "t5", "tool_response": [
            {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "A".repeat(size)}}]}]})
    };
    for (used, warns) in [(356_000_u64, true), (355_999, false)] {
        let path = win.record(&Record::default().with(&said(used)))?;
        let mut call = win.call(BATCH, &path);
        call.extra = image(3_145_728);
        assert_eq!(win.answer(&call)?.warned(), warns, "{used}");
    }
    let path = win.record(&Record::default().with(&said(100_000)))?;
    let mut call = win.call(PROMPT, &path);
    call.extra = json!({"prompt": letters(2_097_152)});
    assert!(win.answer(&call)?.warned());
    Ok(())
}
