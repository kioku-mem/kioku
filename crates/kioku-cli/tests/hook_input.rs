//! What the platform sends to the hook is read with tolerance: an input that is empty, cannot be read, is not UTF-8, is
//! not one whole JSON object, is too big or is nested too deep is an input with no fields, and the hook then answers
//! for the folder where it runs. A big input inside the limit, and one with blanks around it, still count.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use hooks::{brief_of, hook, reply};
use std::path::{Path, PathBuf};
use tasks::ready;

/// The limit of the input of `session-start`, in bytes.
const LIMIT: usize = 1_048_576;

struct Place {
    sandbox: Sandbox,
    here: PathBuf,
    there: PathBuf,
    here_brief: String,
    there_brief: String,
}

fn place() -> Result<Place, Box<dyn std::error::Error>> {
    let (sandbox, here) = ready()?;
    let there = sandbox.add_drawer("other", "projects/other")?;
    for (dir, title) in [(&here, "Mend the gate"), (&there, "Paint the fence white")] {
        let out = sandbox
            .kioku(&["open", "--why", "Because it is needed", "--", title])
            .agent("bo")
            .dir(dir)
            .run()?;
        assert_eq!(out.code, 0, "{out:?}");
    }
    let (_, here_brief) = brief_of(&sandbox, "bo", &here)?;
    let (_, there_brief) = brief_of(&sandbox, "bo", &there)?;
    assert_ne!(here_brief, there_brief);
    Ok(Place {
        sandbox,
        here,
        there,
        here_brief,
        there_brief,
    })
}

/// Runs the hook in the folder `here` with `input`.
fn run(place: &Place, input: &[u8]) -> Result<Out, Box<dyn std::error::Error>> {
    hook(&place.sandbox, Some("bo"), &place.here, input)
}

/// A JSON object whose folder is `dir`, followed by `rest` inside the object.
fn object(dir: &Path, rest: &str) -> String {
    let quoted = serde_json::to_string(&dir.display().to_string()).unwrap_or_default();
    format!("{{\"cwd\":{quoted}{rest}}}")
}

// every kind of broken input is an input with no fields: the answer is the opening of the folder where the hook runs.
#[test]
fn a_broken_input_is_an_input_with_no_fields() -> TestResult {
    let place = place()?;
    let there = &place.there;
    let good = object(there, "");
    let mut broken: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("text", b"this is not json".to_vec()),
        ("list", b"[]".to_vec()),
        ("list with an object", format!("[{good}]").into_bytes()),
        ("string", b"\"cwd\"".to_vec()),
        ("null", b"null".to_vec()),
        ("number", b"123".to_vec()),
        ("true", b"true".to_vec()),
        ("empty object", b"{}".to_vec()),
        ("number folder", b"{\"cwd\":5}".to_vec()),
        ("null folder", b"{\"cwd\":null}".to_vec()),
        (
            "list folder",
            format!("{{\"cwd\":[\"{}\"]}}", there.display()).into_bytes(),
        ),
        ("cut", good.trim_end_matches('}').as_bytes().to_vec()),
        ("tail", format!("{good} and something behind").into_bytes()),
        ("two objects", format!("{good}{good}").into_bytes()),
        (
            "not UTF-8",
            [b"\xff\xfe".as_slice(), good.as_bytes()].concat(),
        ),
    ];
    let mut inside = good.trim_end_matches('}').as_bytes().to_vec();
    inside.extend_from_slice(b",\"x\":\"\xff\xfe\"}");
    broken.push(("not UTF-8 in a value", inside));
    broken.push((
        "deep to the bottom",
        object(
            there,
            &format!(",\"x\":{}{}", "[".repeat(20_000), "]".repeat(20_000)),
        )
        .into_bytes(),
    ));
    broken.push((
        "too big",
        object(there, &format!(",\"pad\":\"{}\"", "x".repeat(2 * LIMIT))).into_bytes(),
    ));
    for (name, input) in &broken {
        let out = run(&place, input)?;
        assert_eq!(reply(&out)?.context, place.here_brief, "{name}");
    }
    Ok(())
}

// an input that is a folder cannot be read: it has no fields either.
// On Windows `File::open` on a directory fails before the process starts.
#[cfg(unix)]
#[test]
fn an_input_that_cannot_be_read_is_an_input_with_no_fields() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let mut folder_input = std::process::Command::new(env!("CARGO_BIN_EXE_kioku"));
    harness::emptied(&mut folder_input);
    folder_input
        .args(hooks::START)
        .env(kioku_core::platform::USER_HOME_VAR, sandbox.user_home())
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", "bo")
        .current_dir(&place.here)
        .stdin(std::fs::File::open(sandbox.outside())?)
        .stderr(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped());
    let done = folder_input.output()?;
    assert!(done.status.success(), "{done:?}");
    assert!(done.stderr.is_empty(), "{done:?}");
    let line = String::from_utf8(done.stdout)?;
    let value: serde_json::Value = serde_json::from_str(&line)?;
    assert_eq!(
        value["hookSpecificOutput"]["additionalContext"],
        place.here_brief.as_str()
    );
    Ok(())
}

// the object of the outside counts as one level: 99 levels count, 101 do not.
#[test]
fn the_nesting_limit_is_a_hundred_levels() -> TestResult {
    let place = place()?;
    for (levels, counts) in [
        (1_usize, true),
        (99, true),
        (100, true),
        (101, false),
        (128, false),
        (129, false),
    ] {
        let deep = levels.saturating_sub(1);
        let value = if deep == 0 {
            "0".to_owned()
        } else {
            format!("{}{}", "[".repeat(deep), "]".repeat(deep))
        };
        let input = object(&place.there, &format!(",\"x\":{value}"));
        let out = run(&place, input.as_bytes())?;
        let expected = if counts {
            &place.there_brief
        } else {
            &place.here_brief
        };
        assert_eq!(&reply(&out)?.context, expected, "{levels} levels");
    }
    // brackets inside a text are not levels
    let input = object(&place.there, &format!(",\"x\":\"{}\"", "[".repeat(500)));
    assert_eq!(
        reply(&run(&place, input.as_bytes())?)?.context,
        place.there_brief
    );
    Ok(())
}

// the limit of the input of this moment is a megabyte: an input of exactly that size counts, one byte more does not.
#[test]
fn the_size_limit_is_a_megabyte() -> TestResult {
    let place = place()?;
    let head = object(&place.there, ",\"pad\":\"");
    let tail = "\"}";
    let fill = LIMIT.saturating_sub(head.len()).saturating_sub(tail.len());
    let exact = format!("{head}{}{tail}", "x".repeat(fill));
    assert_eq!(exact.len(), LIMIT);
    assert_eq!(
        reply(&run(&place, exact.as_bytes())?)?.context,
        place.there_brief
    );
    let over = format!("{head}{}{tail}", "x".repeat(fill.saturating_add(1)));
    assert_eq!(
        reply(&run(&place, over.as_bytes())?)?.context,
        place.here_brief
    );
    Ok(())
}

// what is still good: much more than the folder, blanks and line breaks around the object, and the usual input.
#[test]
fn a_big_input_inside_the_limit_and_blanks_around_it_still_count() -> TestResult {
    let place = place()?;
    let padded = object(
        &place.there,
        &format!(",\"pad\":\"{}\"", "x".repeat(102_400)),
    );
    assert_eq!(
        reply(&run(&place, padded.as_bytes())?)?.context,
        place.there_brief
    );
    let blanks = format!("  \n {}  \n\n", object(&place.there, ""));
    assert_eq!(
        reply(&run(&place, blanks.as_bytes())?)?.context,
        place.there_brief
    );
    let escaped = format!(
        "{{\"c\\u0077d\":{}}}",
        serde_json::to_string(&place.there.display().to_string())?
    );
    assert_eq!(
        reply(&run(&place, escaped.as_bytes())?)?.context,
        place.there_brief
    );
    Ok(())
}
