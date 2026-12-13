//! The gaps of the review of the watch of Claude Code that Antigravity shares and that still hold now that the house says
//! what was written: the files of phrases (the mark of order and the line ends, in both files) and the steps of more than
//! 2 MiB, which are skipped on the safe side.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/agy_watch.rs"]
mod agy_watch;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use agy_watch::{Res, is_line, order, owner, said, watch};
use serde_json::Value;
use tasks::ready;

/// The files of phrases of the house, as these bytes.
fn files(sandbox: &harness::Sandbox, corrections: &[u8], decisions: &[u8]) -> Res<()> {
    let folder = sandbox.house().join(".kioku").join("watch");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(folder.join("corrections"), corrections)?;
    std::fs::write(folder.join("decisions"), decisions)?;
    Ok(())
}

// gap 5: both files lose the mark of order of UTF-8 at their beginning, and in both the lines end with `\n`, `\r\n` or
// `\r`.
#[test]
fn both_files_take_a_mark_and_the_three_line_ends() -> Res<()> {
    let (sandbox, app) = ready()?;
    let heard = |message: &str| -> Res<bool> {
        Ok(
            said(&watch(&sandbox, &app, Some("bo"), &[owner(message)])?)?
                .is_some_and(|t| is_line(&t)),
        )
    };
    files(
        &sandbox,
        b"\xef\xbb\xbfdo not rush ahead\nstop doing\n",
        b"\xef\xbb\xbfwe charge\nfrom now on\n",
    )?;
    for message in [
        "do not rush ahead",
        "we charge",
        "stop doing",
        "from now on",
    ] {
        assert!(heard(message)?, "{message}");
    }
    files(
        &sandbox,
        b"do not rush ahead\rstop doing\r",
        b"we charge\rfrom now on\r",
    )?;
    for message in [
        "do not rush ahead",
        "we charge",
        "stop doing",
        "from now on",
    ] {
        assert!(heard(message)?, "{message}");
    }
    files(
        &sandbox,
        b"filler\r\ndo not rush ahead\r\nstop doing\r\n",
        b"filler\r\n\r\nwe charge\n\rfrom now on\r\n",
    )?;
    for message in [
        "do not rush ahead",
        "we charge",
        "stop doing",
        "from now on",
    ] {
        assert!(heard(message)?, "{message}");
    }
    files(
        &sandbox,
        b"filler\n\xef\xbb\xbfdo not rush ahead\n",
        b"filler\n\xef\xbb\xbfwe charge\n",
    )?;
    for message in ["do not rush ahead", "we charge"] {
        assert!(!heard(message)?, "{message}");
    }
    Ok(())
}

// gap 2: a step of more than 2 MiB is not read, and the safe side is the line: the message before it still counts.
#[test]
fn a_huge_step_is_skipped_and_the_message_counts() -> Res<()> {
    let (sandbox, app) = ready()?;
    files(&sandbox, b"do not rush ahead\n", b"we charge\n")?;
    let mut huge = order("kioku save a b");
    if let Some(object) = huge.as_object_mut() {
        object.insert("pad".to_owned(), Value::String("z".repeat(2_097_152 + 100)));
    }
    let steps = [owner("do not rush ahead"), huge];
    let out = said(&watch(&sandbox, &app, Some("bo"), &steps)?)?;
    assert!(out.is_some_and(|text| is_line(&text)));
    Ok(())
}
