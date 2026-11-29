//! A message of more than 16 MiB is thrown away by the library without an answer: the server stays alive and answers the next call.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use serde_json::json;
use speak::TestResult;

// a line of 20 million bytes is not answered and does not run; the calls after it are answered.
#[test]
fn a_message_over_the_limit_of_the_library_does_not_run_and_the_server_goes_on() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let mut server = sandbox.launch().agent("bo").start()?;
    server.handshake()?;
    let body = "x".repeat(20_000_000);
    let call = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "kioku", "arguments": {"args": ["save", "--kind", "lesson", "Huge", "-"], "input": body}}});
    server.send(&call)?;
    let health = server.run(3, &["health"], None)?;
    assert_eq!(health.status(), Some(0), "{health:?}");
    let list = server.run(4, &["list"], None)?;
    assert_eq!(list.status(), Some(0), "{list:?}");
    let saved: i64 = rusqlite::Connection::open(sandbox.database())?.query_row(
        "SELECT count(*) FROM memory WHERE title = 'Huge'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(saved, 0, "the message over the limit ran");
    let done = server.finish()?;
    assert_eq!(done.code, Some(0));
    assert!(done.stderr.is_empty());
    Ok(())
}
