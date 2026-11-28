//! A query that runs past the ceiling is cut, and the refusal says not to try again and to tell the owner.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::{Class, Error, Options, Store};
use std::time::Duration;

// the ceiling of a query is 30 seconds by default, and a query that passes it is stopped and reported as a refusal
// that says not to retry.
#[test]
fn a_query_past_the_ceiling_is_a_refusal_that_says_not_to_retry() -> TestResult {
    assert_eq!(Options::default().query_timeout, Duration::from_secs(30));
    let temp = Temp::new()?;
    drop(temp.house()?);
    let store = Store::open_with(
        temp.path(),
        Options {
            busy_timeout: Duration::from_secs(1),
            query_timeout: Duration::from_millis(200),
        },
    )?;
    let stopped = store
        .connection()
        .query_row(
            "WITH RECURSIVE forever (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM forever) SELECT count(*) FROM forever",
            [],
            |row| row.get::<_, i64>(0),
        )
        .err()
        .map(Error::from);
    let Some(error) = stopped else {
        return Err("the query was not stopped".into());
    };
    assert_eq!(error.class(), Class::Refused);
    let message = error.to_string();
    assert!(message.contains("do not retry"), "{message}");
    assert!(message.contains("owner"), "{message}");
    assert!(!message.contains("database error"), "{message}");
    Ok(())
}
