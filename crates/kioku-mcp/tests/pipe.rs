//! Only the pipe: nothing on the error output, no network socket, no database kept open between calls, and the way
//! the server leaves when its pipe is closed.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::json;
use speak::{Server, TestResult};
#[cfg(unix)]
use speak::{Watch, open_files};
use std::time::Duration;

fn talk(server: &mut Server) -> TestResult {
    server.handshake()?;
    server.tools(2)?;
    assert_eq!(server.run(3, &["health"], None)?.status(), Some(0));
    let piped = json!({"kind": "lesson", "title": "Piped", "body": "body from the pipe"});
    assert_eq!(server.call(4, "memory_save", &piped)?.status(), Some(0));
    let missing = server.call(5, "memory_show", &json!({"what": "999"}))?;
    assert_eq!(missing.status(), Some(1));
    assert_eq!(server.run(6, &["list", "--bogus"], None)?.status(), Some(2));
    assert_eq!(server.run(7, &[], None)?.status(), Some(2));
    server.call_raw(8, &json!({"words": ["list"], "agent": "pat"}))?;
    server.call_raw(
        9,
        &json!({"words": ["hook", "claude-code", "session-start"]}),
    )?;
    Ok(())
}

// the output holds only messages (the client fails on any other line), the error output holds nothing, the exit is 0.
#[test]
fn the_output_holds_only_messages_and_the_error_output_nothing() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    talk(&mut server)?;
    let done = server.finish()?;
    assert_eq!(done.code, Some(0));
    assert!(
        done.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(done.left.is_empty(), "{:?}", done.left);
    Ok(())
}

// no socket is open at rest or during the calls (looked at over and over), and the database is closed between calls.
// The open files are read in /proc or with lsof, which Windows does not have.
#[cfg(unix)]
#[test]
fn no_socket_is_ever_open_and_the_database_is_closed_between_calls() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    let watch = Watch::start(server.pid());
    server.handshake()?;
    for round in 0..20_i64 {
        let id = round.saturating_add(10);
        // a body of words of its own, so that the door of save does not find the rounds alike
        let body = format!("r{round}a r{round}b r{round}c r{round}d");
        let fields = json!({"kind": "lesson", "title": format!("Watched {round}"), "body": body});
        assert_eq!(server.call(id, "memory_save", &fields)?.status(), Some(0));
        std::thread::sleep(Duration::from_millis(30));
        let resting = open_files(server.pid())?;
        assert!(
            !resting.iter().any(|link| link.contains("kioku.db")),
            "the database stays open: {resting:?}"
        );
        assert!(
            !resting.iter().any(|link| link.starts_with("socket:")),
            "a socket is open: {resting:?}"
        );
    }
    server.call(50, "memory_brief", &json!({}))?;
    let seen = watch.stop()?;
    assert!(
        !seen.iter().any(|link| link.starts_with("socket:")),
        "a socket was open during a call: {seen:?}"
    );
    server.finish()?;
    Ok(())
}

// every call opens the house anew: what another terminal writes between two calls, and a house born after the start, are seen.
#[test]
fn the_server_keeps_nothing_between_calls() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let first = server.run(2, &["list", "--all"], None)?;
    assert!(!first.text().contains("Betweenthecalls"));
    sandbox.ok(
        "bo",
        &[
            "open",
            "--why",
            "Opened between the calls",
            "Betweenthecalls",
        ],
    )?;
    let second = server.run(3, &["list", "--all"], None)?;
    assert!(second.text().contains("Betweenthecalls"), "{second:?}");
    server.finish()?;
    let born = sandbox.root().join("not-yet");
    std::fs::create_dir_all(&born)?;
    let mut server = sandbox.launch().agent("pat").house(&born).start()?;
    server.handshake()?;
    let before = server.run(2, &["health"], None)?;
    assert_eq!(before.status(), Some(3), "{before:?}");
    let init = sandbox
        .kioku(&["admin", "init", "--owner", "pat"])
        .house(&born)
        .run()?;
    assert_eq!(init.code, 0, "{init:?}");
    let after = server.run(3, &["health"], None)?;
    assert_eq!(after.status(), Some(0), "{after:?}");
    server.finish()?;
    Ok(())
}

// the pipe closed without a word: the server leaves with 0, in silence, in less than ten seconds.
#[test]
fn closing_the_pipe_before_any_word_ends_the_server_with_0_and_silence() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let server = sandbox.launch().agent("bo").start()?;
    let done = server.finish()?;
    assert_eq!(
        done.code,
        Some(0),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(
        done.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(done.seconds < 10.0, "{} seconds", done.seconds);
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let done = server.finish()?;
    assert_eq!(done.code, Some(0));
    assert!(done.stderr.is_empty());
    assert!(done.seconds < 10.0, "{} seconds", done.seconds);
    Ok(())
}

// the pipe closed with a call in flight for longer than the library waits (5 seconds): the server waits for the call, that is done, and leaves with 0 in silence.
#[test]
fn closing_the_pipe_with_a_call_in_flight_waits_for_the_call() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let busy = rusqlite::Connection::open(sandbox.database())?;
    busy.execute_batch("BEGIN EXCLUSIVE")?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    server.send(&Server::tool_message(
        2,
        "memory_save",
        &json!({"kind": "lesson", "title": "Inflight", "body": "body of the call in flight"}),
    ))?;
    std::thread::sleep(Duration::from_millis(500));
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        busy.execute_batch("COMMIT").ok();
    });
    let done = server.finish()?;
    release.join().map_err(|_| "the releasing thread stopped")?;
    assert_eq!(
        done.code,
        Some(0),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(
        done.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(
        done.seconds >= 5.0,
        "the server left in {} seconds: it did not wait for the call",
        done.seconds
    );
    assert!(done.seconds < 25.0, "{} seconds", done.seconds);
    let saved: i64 = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT count(*) FROM memory WHERE title = 'Inflight'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(saved, 1, "the call in flight was lost");
    Ok(())
}
