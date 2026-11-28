//! What the database refuses and records by itself when a memory is pinned to the paper where its rule lives, and
//! how the pin passes to the memory that replaces it.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide behind
//! another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use rusqlite::Connection;
use tasks::{TestResult, ready, refused, scalar};

const ONLY_THE_OWNER: &str = "kioku pin";
const A_PAPER: &str = "paper";

fn memory(conn: &Connection, owner: &str) -> Result<(), Box<dyn std::error::Error>> {
    conn.execute_batch(&format!(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'A rule', 'Its body', '{owner}')"
    ))?;
    Ok(())
}

fn pin(memory: i64, paper: &str, agent: &str) -> String {
    format!("INSERT INTO pin (memory, paper, agent) VALUES ({memory}, '{paper}', '{agent}')")
}

fn replace(old: i64, new: i64, agent: &str) -> String {
    format!(
        "INSERT INTO supersession (old, new, agent, reason) VALUES ({old}, {new}, '{agent}', 'Sharper')"
    )
}

fn papers(conn: &Connection, memory: i64) -> Result<String, Box<dyn std::error::Error>> {
    scalar(
        conn,
        &format!(
            "SELECT coalesce(group_concat(paper || '/' || agent, ';'), '-') FROM (SELECT * FROM pin WHERE memory = {memory} ORDER BY id)"
        ),
    )
}

// a pin of the owner of a current memory is kept, and writes its event with the memory and the paper.
#[test]
fn a_pin_of_the_owner_of_a_current_memory_is_kept_with_its_event() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&pin(1, "docs/gate.md", "ana"))?;
    assert_eq!(papers(&conn, 1)?, "docs/gate.md/ana");
    let event = scalar(
        &conn,
        "SELECT agent || '|' || memory || '|' || detail FROM event WHERE action = 'pinned'",
    )?;
    assert_eq!(event, "ana|1|docs/gate.md");
    Ok(())
}

// only the owner of a memory that exists and is current pins it; a worker owns no memory, so it pins none.
#[test]
fn only_the_owner_of_a_current_memory_pins_it() -> TestResult {
    let (_temp, conn) = ready()?;
    refused(&conn, &pin(1, "docs/a.md", "bo"), ONLY_THE_OWNER);
    refused(&conn, &pin(999, "docs/a.md", "ana"), ONLY_THE_OWNER);
    refused(&conn, &pin(1, "docs/a.md", "nobody"), ONLY_THE_OWNER);
    refused(&conn, &pin(1, "docs/a.md", "wil"), ONLY_THE_OWNER);
    memory(&conn, "ana")?;
    conn.execute_batch(&replace(2, 1, "ana"))?;
    refused(&conn, &pin(2, "docs/a.md", "ana"), ONLY_THE_OWNER);
    memory(&conn, "ana")?;
    conn.execute_batch("DROP TRIGGER memory_keep")?;
    conn.execute_batch("UPDATE memory SET state = 'archived' WHERE id = 3")?;
    refused(&conn, &pin(3, "docs/a.md", "ana"), ONLY_THE_OWNER);
    assert_eq!(scalar(&conn, "SELECT count(*) FROM pin")?, "0");
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'pinned'")?,
        "0"
    );
    Ok(())
}

// the paper is one line of at most 200 letters, counted as letters, and not blank.
#[test]
fn a_paper_is_one_line_of_at_most_two_hundred_letters() -> TestResult {
    let (_temp, conn) = ready()?;
    refused(&conn, &pin(1, "", "ana"), A_PAPER);
    refused(&conn, &pin(1, "   ", "ana"), A_PAPER);
    refused(&conn, &pin(1, "docs/a.md\ndocs/b.md", "ana"), A_PAPER);
    refused(&conn, &pin(1, "docs/a.md\rdocs/b.md", "ana"), A_PAPER);
    refused(&conn, &pin(1, &"a".repeat(201), "ana"), A_PAPER);
    refused(&conn, &pin(1, &"\u{f1}".repeat(201), "ana"), A_PAPER);
    assert_eq!(scalar(&conn, "SELECT count(*) FROM pin")?, "0");
    conn.execute_batch(&pin(1, &"\u{f1}".repeat(200), "ana"))?;
    conn.execute_batch(&pin(1, &"a".repeat(200), "ana"))?;
    conn.execute_batch(&pin(1, "docs/my gate.md", "ana"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM pin")?, "3");
    Ok(())
}

// pinning to the paper where the memory lives now changes nothing; going back to an older paper is a change.
#[test]
fn pinning_to_the_paper_where_it_lives_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&pin(1, "docs/a.md", "ana"))?;
    refused(&conn, &pin(1, "docs/a.md", "ana"), "already");
    conn.execute_batch(&pin(1, "docs/b.md", "ana"))?;
    conn.execute_batch(&pin(1, "docs/a.md", "ana"))?;
    assert_eq!(
        papers(&conn, 1)?,
        "docs/a.md/ana;docs/b.md/ana;docs/a.md/ana"
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'pinned'")?,
        "3"
    );
    Ok(())
}

// a pin is kept for good.
#[test]
fn a_pin_is_never_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&pin(1, "docs/a.md", "ana"))?;
    refused(
        &conn,
        "UPDATE pin SET paper = 'docs/b.md'",
        "cannot be changed",
    );
    refused(&conn, "DELETE FROM pin", "cannot be deleted");
    assert_eq!(papers(&conn, 1)?, "docs/a.md/ana");
    Ok(())
}

// replacing a pinned memory pins the new one to the same paper, in the name of its owner, and the old one keeps its
// pin; replacing one that is not pinned pins nothing.
#[test]
fn the_pin_passes_to_the_memory_that_replaces_it() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&pin(1, "docs/a.md", "ana"))?;
    memory(&conn, "ana")?;
    conn.execute_batch(&replace(1, 2, "ana"))?;
    assert_eq!(papers(&conn, 2)?, "docs/a.md/ana");
    assert_eq!(papers(&conn, 1)?, "docs/a.md/ana");
    let event = scalar(
        &conn,
        "SELECT agent || '|' || detail FROM event WHERE action = 'pinned' AND memory = 2",
    )?;
    assert_eq!(event, "ana|docs/a.md");
    memory(&conn, "ana")?;
    memory(&conn, "ana")?;
    conn.execute_batch(&replace(3, 4, "ana"))?;
    assert_eq!(papers(&conn, 4)?, "-");
    assert_eq!(scalar(&conn, "SELECT count(*) FROM pin")?, "2");
    Ok(())
}

// merging: the new memory takes the paper of the first replaced memory that has one, in the order the replacements
// are written, and one pin only.
#[test]
fn a_merge_takes_the_paper_of_the_first_one_that_has_one() -> TestResult {
    let (_temp, conn) = ready()?;
    for _ in 0..4 {
        memory(&conn, "ana")?;
    }
    conn.execute_batch(&pin(2, "docs/second.md", "ana"))?;
    conn.execute_batch(&pin(3, "docs/third.md", "ana"))?;
    conn.execute_batch(&replace(1, 5, "ana"))?;
    conn.execute_batch(&replace(2, 5, "ana"))?;
    conn.execute_batch(&replace(3, 5, "ana"))?;
    conn.execute_batch(&replace(4, 5, "ana"))?;
    assert_eq!(papers(&conn, 5)?, "docs/second.md/ana");
    Ok(())
}

// a memory that has a pin of its own keeps it when it replaces another one that is pinned elsewhere.
#[test]
fn a_memory_with_a_pin_keeps_it_when_it_replaces_another() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&pin(1, "docs/a.md", "ana"))?;
    memory(&conn, "ana")?;
    conn.execute_batch(&pin(2, "docs/own.md", "ana"))?;
    conn.execute_batch(&replace(1, 2, "ana"))?;
    assert_eq!(papers(&conn, 2)?, "docs/own.md/ana");
    Ok(())
}
