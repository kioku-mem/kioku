//! The record of the conversation and the deadline: a record that cannot be read is no work and no failure; the record
//! is read from its end and up to 16 MiB; a line that cannot be read is skipped; and what does not end is cut at the
//! deadline, with `{}` and status 0, before the platform gives up on the hook.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use stops::{World, answer, dump, notice, said_nothing};

fn filler() -> String {
    serde_json::json!({"type": "attachment", "attachment": {"type": "deferred_tools_record", "content": "z".repeat(100_000)}}).to_string()
}

fn closes_with(world: &World, text: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    std::fs::write(world.record_path(), text)?;
    answer(
        &world
            .runner()
            .agent("bo")
            .stdin(world.input(&world.record_path()).to_string().as_bytes())
            .run()?,
    )
}

// a record that cannot be read, or that has no lines of a conversation, is nothing to look at.
#[test]
fn a_record_that_cannot_be_read_gives_nothing() -> TestResult {
    let world = World::new()?;
    let good = world.two_in_forge().text();
    for (name, text) in [
        ("empty", String::new()),
        ("text", "this is not json\nnor this\n".to_owned()),
        (
            "garbage",
            "\u{1}garbage\n[]\nnull\n123\n\"x\"\n{}\n".to_owned(),
        ),
        ("only blanks", "\n\n   \n".to_owned()),
    ] {
        said_nothing(closes_with(&world, &text)?, name)?;
    }
    notice(closes_with(&world, &good)?)?;
    Ok(())
}

// a line that is broken in the middle, one that is cut at the end because the platform writes by pieces, blank lines and
// a line nested thousands of levels are skipped, and the rest counts.
#[test]
fn a_line_that_cannot_be_read_is_skipped_and_the_rest_counts() -> TestResult {
    let world = World::new()?;
    let good = world.two_in_forge().text();
    let cut = "{\"type\":\"assistant\",\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"tool_use\",\"id\":\"zz\",\"na";
    let forms = [
        format!("not json\n{good}{cut}"),
        format!("{good}\n\n   \n"),
        format!("{good}{cut}\n"),
    ];
    for text in forms {
        let found = notice(closes_with(&world, &text)?)?;
        assert!(found.contains("gate.rs"), "{found}");
    }
    let lines: Vec<&str> = good.lines().collect();
    let nested = format!(
        "{{\"type\": \"assistant\", \"x\": {}{}}}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    let mut text = String::new();
    for (index, line) in lines.iter().enumerate() {
        text.push_str(line);
        text.push('\n');
        if index == 1 {
            text.push_str(&nested);
            text.push('\n');
        }
    }
    notice(closes_with(&world, &text)?)?;
    Ok(())
}

// a line of 3 MiB in the middle does not drop the record; a record of 40 MiB of old things is read from its end and
// quickly; what was written further back than 16 MiB from the end is not looked at.
#[test]
fn a_big_record_is_read_from_its_end_within_its_reach() -> TestResult {
    let world = World::new()?;
    let good = world.two_in_forge().text();
    let lines: Vec<&str> = good.lines().collect();
    let big = serde_json::json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "big", "content": "y".repeat(3 * 1_048_576)}]}}).to_string();
    let mut middle = String::new();
    for (index, line) in lines.iter().enumerate() {
        middle.push_str(line);
        middle.push('\n');
        if index == 2 {
            middle.push_str(&big);
            middle.push('\n');
        }
    }
    let found = notice(closes_with(&world, &middle)?)?;
    assert!(found.contains("hinge.rs"), "{found}");
    let old = filler();
    let mut forty = String::new();
    for _ in 0..420 {
        forty.push_str(&old);
        forty.push('\n');
    }
    forty.push_str(&good);
    let started = Instant::now();
    notice(closes_with(&world, &forty)?)?;
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "{:?}",
        started.elapsed()
    );
    let mut far = good.clone();
    for _ in 0..210 {
        far.push_str(&old);
        far.push('\n');
    }
    said_nothing(
        closes_with(&world, &far)?,
        "written more than 16 MiB from the end",
    )?;
    Ok(())
}

/// Runs the hook with `input` held open for `hold` seconds and says how long it took and what it answered.
fn held(
    world: &World,
    deadline: Option<&str>,
    hold: u64,
) -> Result<(Duration, String), Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kioku"));
    harness::emptied(&mut command)
        .args(stops::STOP)
        .env(kioku_core::platform::USER_HOME_VAR, world.sb.user_home())
        .env("KIOKU_HOME", world.house())
        .env("KIOKU_AGENT", "bo")
        .current_dir(world.house())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(seconds) = deadline {
        command.env("KIOKU_HOOK_DEADLINE", seconds);
    }
    let started = Instant::now();
    let mut child = command.spawn()?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    stdin.write_all(b"{\"transcript_path\":")?;
    let keeper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(hold));
        drop(stdin);
    });
    let done = child.wait_with_output()?;
    let took = started.elapsed();
    keeper.join().ok();
    assert_eq!(done.status.code(), Some(0), "{done:?}");
    assert!(done.stderr.is_empty(), "{done:?}");
    Ok((took, String::from_utf8_lossy(&done.stdout).into_owned()))
}

// an input that does not end is cut at the deadline: 2 s when it is asked, 5 s when it is not, with `{}` and status 0.
#[test]
fn an_input_that_does_not_end_is_cut_at_the_deadline() -> TestResult {
    let world = World::new()?;
    let (took, said) = held(&world, Some("2"), 8)?;
    assert_eq!(said, "{}\n");
    assert!(
        took >= Duration::from_millis(1500) && took < Duration::from_secs(7),
        "{took:?}"
    );
    let (took, said) = held(&world, None, 13)?;
    assert_eq!(said, "{}\n");
    assert!(
        took >= Duration::from_secs(4) && took < Duration::from_secs(9),
        "{took:?}"
    );
    Ok(())
}

// a record that does not end (a pipe with no writer) is cut at the deadline too.
#[cfg(unix)]
#[test]
fn a_record_that_does_not_end_is_cut_at_the_deadline() -> TestResult {
    let world = World::new()?;
    let pipe = world.sb.root().join("pipe.jsonl");
    let made = Command::new("mkfifo").arg(&pipe).status()?;
    assert!(made.success());
    let started = Instant::now();
    let out = world
        .runner()
        .agent("bo")
        .env("KIOKU_HOOK_DEADLINE", "2")
        .stdin(world.input(&pipe).to_string().as_bytes())
        .run()?;
    let took = started.elapsed();
    assert_eq!(answer(&out)?, None);
    assert!(
        took >= Duration::from_millis(1500) && took < Duration::from_secs(7),
        "{took:?}"
    );
    Ok(())
}

// a base that another connection holds is waited for until the deadline cuts it, well before the platform gives up.
#[test]
fn a_busy_base_is_cut_at_the_deadline() -> TestResult {
    let world = World::new()?;
    std::fs::write(world.record_path(), world.two_in_forge().text())?;
    let input = world.input(&world.record_path()).to_string();
    let holder = world.sb.raw()?;
    holder.execute_batch("PRAGMA locking_mode = exclusive; BEGIN IMMEDIATE; CREATE TABLE IF NOT EXISTS zz_hold(x); INSERT INTO zz_hold VALUES (1);")?;
    let started = Instant::now();
    let out = world.runner().agent("bo").stdin(input.as_bytes()).run()?;
    let took = started.elapsed();
    assert_eq!(answer(&out)?, None);
    assert!(took < Duration::from_secs(9), "{took:?}");
    holder.execute_batch("ROLLBACK;")?;
    drop(holder);
    notice(answer(
        &world.runner().agent("bo").stdin(input.as_bytes()).run()?,
    )?)?;
    Ok(())
}

// a deadline that is not whole seconds from 1 to 600 is not read: the one of the moment holds, and the hook bounces.
#[test]
fn a_deadline_that_is_not_good_is_not_read() -> TestResult {
    let world = World::new()?;
    let rec = world.two_in_forge();
    for value in [
        "0",
        "abc",
        "-3",
        "601",
        "",
        "2.5",
        " 2",
        "99999999999999999999",
        "1",
        "600",
    ] {
        let found = world.close_run(
            world.runner().agent("bo").env("KIOKU_HOOK_DEADLINE", value),
            &rec,
        )?;
        assert!(found.is_some(), "the deadline {value:?}");
    }
    Ok(())
}

// the moment writes nothing: the database is the same after the hook, and nothing is left in the record's folder.
#[test]
fn the_moment_writes_nothing() -> TestResult {
    let world = World::new()?;
    let before = dump(&world.sb)?;
    for _ in 0..3 {
        notice(world.close(Some("bo"), &world.two_in_forge())?)?;
        said_nothing(world.close(Some("wil"), &world.two_in_forge())?, "a worker")?;
    }
    assert_eq!(dump(&world.sb)?, before);
    Ok(())
}
