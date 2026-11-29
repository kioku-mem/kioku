//! What is used of the context, read from the record of the conversation by its tail: the usage of the last real message
//! of the assistant, with the lines that do not count, the usage that cannot be believed, the zero after a compact, the
//! reach of the tail, the lines that are too deep and the paths that the record may be given as.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use serde_json::{Value, json};
use window::{PROMPT, Record, Res, Window, hello, letters, said, side, synthetic};

/// The threshold of these tests is 400000: it warns from 360000 used.
const WARNS: u64 = 360_000;

fn warns(win: &Window, record: &Record) -> Res<bool> {
    win.warns(PROMPT, record, &[])
}

fn padded_line(size: usize) -> String {
    format!(
        r#"{{"type":"system","subtype":"info","pad":"{}"}}"#,
        "z".repeat(size)
    )
}

// the last message of the assistant is the one that counts, and what comes before it does not.
#[test]
fn the_last_usage_is_the_one_that_counts() -> Res<()> {
    let win = Window::new()?;
    let r = Record::default;
    assert!(warns(
        &win,
        &r().with(&said(100_000)).with(&hello()).with(&said(370_000))
    )?);
    assert!(!warns(
        &win,
        &r().with(&said(370_000)).with(&hello()).with(&said(100_000))
    )?);
    Ok(())
}

// the messages of a subagent and the ones that the platform makes up are not looked at, and the search goes on.
#[test]
fn a_subagent_and_a_synthetic_message_do_not_count() -> Res<()> {
    let win = Window::new()?;
    let r = Record::default;
    assert!(warns(&win, &r().with(&said(370_000)).with(&side(5_000)))?);
    assert!(warns(&win, &r().with(&said(370_000)).with(&synthetic()))?);
    assert!(!warns(
        &win,
        &r().with(&said(100_000)).with(&side(370_000))
    )?);
    Ok(())
}

// after a compact and before an answer nothing is used; the answer that comes after counts.
#[test]
fn after_a_compact_what_is_used_is_zero_until_an_answer() -> Res<()> {
    let win = Window::new()?;
    let r = Record::default;
    assert!(!warns(
        &win,
        &r().with(&said(395_000))
            .with(&window::cut("auto", json!(999_000)))
    )?);
    assert!(warns(
        &win,
        &r().with(&said(395_000))
            .with(&window::cut("manual", json!(1)))
            .with(&said(370_000))
    )?);
    Ok(())
}

// a usage with a field that is not a whole number of zero or more, with a count that does not fit in 64 bits or whose sum
// overflows, is skipped as a whole and the search goes back to the one before it; a field that is missing or null is zero.
#[test]
fn a_usage_that_cannot_be_believed_is_skipped() -> Res<()> {
    let win = Window::new()?;
    let bad = |field: &str, value: Value| {
        let mut line = said(390_000);
        line["message"]["usage"][field] = value;
        line
    };
    let r = Record::default;
    for value in [
        json!("much"),
        json!([1]),
        json!(true),
        json!(-1),
        json!(1.5),
        json!(18_446_744_073_709_551_616.0_f64),
    ] {
        assert!(
            warns(
                &win,
                &r().with(&said(370_000))
                    .with(&bad("output_tokens", value.clone()))
            )?,
            "{value}"
        );
        assert!(
            !warns(
                &win,
                &r().with(&said(100_000))
                    .with(&bad("output_tokens", value.clone()))
            )?,
            "{value}"
        );
    }
    let text = r#"{"type":"assistant","isSidechain":false,"message":{"model":"claude-opus-5-5","usage":{"input_tokens":2,"cache_creation_input_tokens":1000,"cache_read_input_tokens":369000,"output_tokens":18446744073709551615}}}"#;
    assert!(warns(&win, &r().with(&said(370_000)).raw(text))?);
    assert!(!warns(&win, &r().with(&said(100_000)).raw(text))?);
    let exact = text.replace("18446744073709551615", "18446744073709551616");
    assert!(!warns(&win, &r().with(&said(100_000)).raw(&exact))?);
    let big = text.replace("18446744073709551615", "9000000000000000000");
    assert!(warns(&win, &r().with(&said(100_000)).raw(&big))?);
    let mut none = said(390_000);
    none["message"].as_object_mut().map(|m| m.remove("usage"));
    assert!(warns(&win, &r().with(&said(370_000)).with(&none))?);
    let mut missing = said(390_000);
    missing["message"]["usage"]
        .as_object_mut()
        .map(|u| u.remove("output_tokens"));
    assert!(warns(&win, &r().with(&missing))?);
    let mut null = said(390_000);
    null["message"]["usage"]["output_tokens"] = Value::Null;
    assert!(warns(&win, &r().with(&null))?);
    Ok(())
}

// nothing is invented: a record with no usage, one that does not exist, one that is a folder, no path, a path that is not a
// text, or one that is not absolute (and does not begin with `~/`) says nothing.
#[test]
fn what_is_not_known_is_not_guessed() -> Res<()> {
    let win = Window::new()?;
    let none = Record::default()
        .raw("it is not json")
        .raw("{}")
        .with(&hello());
    assert!(!warns(&win, &none)?);
    let full = win.record(&Record::default().with(&said(370_000)))?;
    let session = |win: &Window, extra: Value, record: Option<&std::path::Path>| -> Res<bool> {
        let mut call = win.call(PROMPT, &full);
        call.record = record.map(std::path::Path::to_path_buf);
        call.extra = extra;
        Ok(win.answer(&call)?.warned())
    };
    assert!(session(&win, json!({}), Some(&full))?);
    assert!(!session(
        &win,
        json!({}),
        Some(&win.sandbox.root().join("missing.jsonl"))
    )?);
    assert!(!session(&win, json!({}), Some(win.sandbox.root()))?);
    assert!(!session(&win, json!({}), None)?);
    assert!(!session(&win, json!({"transcript_path": 5}), None)?);
    assert!(!session(
        &win,
        json!({"transcript_path": "relative.jsonl"}),
        None
    )?);
    Ok(())
}

// a path that begins with `~/` is read from the home of the process; `~` alone and `~name/` are not paths.
#[test]
fn a_path_with_a_tilde_is_read_from_the_home() -> Res<()> {
    let win = Window::new()?;
    let home = win.sandbox.user_home();
    let line = |used: u64| format!("{}\n", said(used));
    std::fs::write(home.join("full.jsonl"), line(370_000))?;
    std::fs::write(home.join("empty.jsonl"), line(100_000))?;
    let with = |path: &str| -> Res<bool> {
        let full = win.record(&Record::default())?;
        let mut call = win.call(PROMPT, &full);
        call.record = None;
        call.extra = json!({"transcript_path": path});
        Ok(win.answer(&call)?.warned())
    };
    assert!(with("~/full.jsonl")?);
    assert!(!with("~/empty.jsonl")?);
    assert!(!with("~other/full.jsonl")?);
    assert!(!with("~")?);
    assert!(!with("~/missing.jsonl")?);
    Ok(())
}

// the tail is the last 16 MiB: a usage that lies whole inside is found with 8 MiB of other lines after it, a record of
// exactly 16 MiB is read whole and one byte more loses its first line.
#[test]
fn the_tail_is_sixteen_mebibytes() -> Res<()> {
    let win = Window::new()?;
    let line = padded_line(1_048_000);
    let mut record = Record::default().with(&said(10_000)).with(&said(380_000));
    for _ in 0..8 {
        record = record.raw(&line);
    }
    assert!(warns(&win, &record)?);
    let mut far = Record::default().with(&said(380_000));
    for _ in 0..20 {
        far = far.raw(&line);
    }
    assert!(!warns(&win, &far)?);
    let first = said(370_000).to_string();
    for (size, found) in [(16_777_216_usize, true), (16_777_217, false)] {
        let pre = r#"{"type":"system","subtype":"info","pad":""#;
        let fill = size - first.len() - 1 - pre.len() - 3;
        let text = format!("{first}\n{pre}{}\"}}\n", "z".repeat(fill));
        assert_eq!(text.len(), size);
        let path = win.sandbox.root().join(format!("big-{size}.jsonl"));
        std::fs::write(&path, text)?;
        let call = win.call(PROMPT, &path);
        assert_eq!(win.answer(&call)?.warned(), found, "{size}");
    }
    Ok(())
}

// a line that takes many blocks of reading is read whole.
#[test]
fn a_line_of_three_mebibytes_is_read_whole() -> Res<()> {
    let win = Window::new()?;
    let mut big = said(370_000);
    big["message"]["content"][0]["text"] = Value::String(letters(3_145_728));
    assert!(warns(
        &win,
        &Record::default().with(&said(10_000)).with(&big)
    )?);
    Ok(())
}

// a line that is not worth reading, or that nests without end, does not stop the hook, and lines of 99 and 100 levels are
// read while the one of 101 is skipped as a whole.
#[test]
fn a_line_that_is_too_deep_is_skipped() -> Res<()> {
    let win = Window::new()?;
    let deep = |levels: usize, text: &str| {
        let inner = levels - 2;
        format!(
            r#"{{"type":"user","message":{{"role":"user","content":{}"{text}"{}}}}}"#,
            "[".repeat(inner),
            "]".repeat(inner)
        )
    };
    let text = letters(116_000);
    for (levels, counts) in [(99_usize, true), (100, true), (101, false)] {
        let record = Record::default()
            .with(&said(300_000))
            .raw(&deep(levels, &text));
        assert_eq!(warns(&win, &record)?, counts, "{levels} levels");
    }
    let record = |inner: usize| {
        Record::default().with(&said(370_000)).raw(&format!(
            r#"{{"type":"user","message":{{"content":{}"x"{}}}}}"#,
            "[".repeat(inner),
            "]".repeat(inner)
        ))
    };
    for inner in [900, 5_000] {
        assert!(warns(&win, &record(inner))?, "{inner}");
    }
    let open = format!(
        r#"{{"type": "user", "message": {{"content": {}{}}}}}"#,
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert!(warns(
        &win,
        &Record::default().with(&said(370_000)).raw(&open)
    )?);
    assert!(warns(&win, &Record::default().with(&said(WARNS)))?);
    Ok(())
}
