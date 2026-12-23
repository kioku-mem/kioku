//! Packages that agree with their own sum and say what no house could have said: the rules of the database do not run while
//! a package comes in, so the import checks them, and what honest nodes do still crosses.

#[path = "support/house.rs"]
mod house;
#[path = "support/nodes.rs"]
mod nodes;
#[path = "support/packages.rs"]
mod packages;
#[path = "support/tasks.rs"]
mod tasks;

use kioku_core::AgentKind;
use nodes::{Node, Outcome, cross, new_rows};
use packages::{between, changed, edited, key, refused, sender};
use tasks::TestResult;

/// The lines that this memory and this task are in.
const MEMORY: &str = r#""title":"Retries""#;
const TASK: &str = r#"{"t":"task""#;

// a row under the key of another one would keep the other one out of the house for ever.
#[test]
fn a_row_under_a_key_that_is_not_its_own_does_not_come_in() -> TestResult {
    let (_a, mut b, text) = sender()?;
    for mark in [MEMORY, TASK, r#"{"t":"event""#, r#"{"t":"version""#] {
        let forged = changed(&text, mark, |line| {
            let gid = between(line, r#""g":""#, "\"")?;
            Ok(line.replacen(gid, &"0f".repeat(16), 1))
        })?;
        refused(&mut b, &forged, "its key is not the one of what it says")?;
    }
    // the text changed under the key it had.
    let other = changed(&text, MEMORY, |line| {
        Ok(line.replacen("Retries", "Retried", 1))
    })?;
    refused(&mut b, &other, "its key is not the one of what it says")?;
    b.store.sync_import("pat", &text)?;
    Ok(())
}

/// Two notes that say the very same, at the same moment.
const NOTES: &str = "INSERT INTO task_note (task, author, text) VALUES ('home-a1b2', 'ana', 'again'), ('home-a1b2', 'ana', 'again')";

// two rows that say the same are told apart by their turn, whether they cross together or one after the other; a turn
// with none before it is not one.
#[test]
fn rows_that_say_the_same_cross_by_their_turns() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    a.sql(NOTES)?;
    let text = a.store.sync_export("pat", None)?.text;
    let core = between(
        text.lines()
            .find(|line| line.starts_with(r#"{"t":"note""#))
            .ok_or("no note")?,
        r#","c":"#,
        r#","x":"#,
    )?;
    let (second, fourth) = (
        key("note", &format!("{core}\n2"))?,
        key("note", &format!("{core}\n4"))?,
    );
    assert!(text.contains(&second), "{text}");
    let ahead = changed(&text, &format!(r#"{{"t":"note","g":"{second}""#), |line| {
        Ok(line.replacen(&second, &fourth, 1))
    })?;
    b.save("Its own", "Of b")?;
    refused(&mut b, &ahead, "its key is not the one of what it says")?;
    cross(&mut a, &mut b)?;
    assert_eq!(b.column("SELECT text FROM task_note")?, ["again", "again"]);
    Ok(())
}

fn imported(owner: &str, origin: &str, title: &str) -> String {
    format!(
        "INSERT INTO memory (drawer, kind, title, body, owner, created_at, origin, via) \
         VALUES ('home', 'lesson', '{title}', 'Text', '{owner}', '2020-01-01T00:00:00.000Z', '{origin}', 'import')"
    )
}

// what a node keeps in another form than it came goes on to a third one as it was said, so it has the same key there.
#[test]
fn what_is_kept_in_another_form_is_handed_on_as_it_was_said() -> TestResult {
    let (mut a, mut b, mut c) = (Node::of("pat")?, Node::of("pat")?, Node::of("pat")?);
    // the same old record brought by two agents, and one old record with two texts.
    a.sql(&imported("ana", "old:1", "Same"))?;
    b.sql(&imported("bo", "old:1", "Same"))?;
    a.sql(&imported("ana", "old:2", "One text"))?;
    b.sql(&imported("ana", "old:2", "Another text"))?;
    a.sql("INSERT INTO link (a, b, agent) VALUES (1, 2, 'ana')")?;
    cross(&mut a, &mut b)?;
    assert_eq!(b.column("SELECT title FROM memory")?.len(), 3);
    cross(&mut b, &mut c)?;
    assert_eq!(b.holds()?, c.holds()?);
    // the third one knows every row of the first one by its key.
    assert_eq!(new_rows(&cross(&mut a, &mut c)?), 0);
    cross(&mut c, &mut a)?;
    assert_eq!(new_rows(&cross(&mut a, &mut b)?), 0);
    Ok(())
}

// two memories of one agent from one number of an old store: the second one loses the mark and keeps its key.
#[test]
fn a_memory_that_loses_its_mark_keeps_its_key() -> TestResult {
    let (mut a, mut b, mut c) = (Node::of("pat")?, Node::of("pat")?, Node::of("pat")?);
    for (node, title) in [(&a, "In a"), (&b, "In b")] {
        node.sql(&format!(
            "INSERT INTO memory (drawer, kind, title, body, owner, origin) VALUES ('home', 'lesson', '{title}', 'Text', 'ana', 'engram:7')"
        ))?;
    }
    cross(&mut a, &mut b)?;
    assert_eq!(
        b.column("SELECT title FROM memory WHERE origin IS NULL")?,
        ["In a"]
    );
    cross(&mut b, &mut c)?;
    assert_eq!(b.holds()?, c.holds()?);
    assert_eq!(new_rows(&cross(&mut a, &mut c)?), 0);
    Ok(())
}

// the rules that keep a memory and a task as they were written look at the dash of the global id.
#[test]
fn a_global_id_without_a_dash_does_not_come_in() -> TestResult {
    let (_a, mut b, text) = sender()?;
    for mark in [MEMORY, TASK] {
        let forged = changed(&text, mark, |line| {
            let uid = between(line, r#""uid":""#, "\"")?;
            packages::keyed(&line.replacen(uid, &"0a".repeat(16), 1))
        })?;
        refused(&mut b, &forged, "the field uid is missing or wrong")?;
    }
    b.store.sync_import("pat", &text)?;
    for sql in [
        "UPDATE memory SET body = 'Other' WHERE title = 'Retries'",
        "UPDATE task SET title = 'Other'",
    ] {
        assert!(b.sql(sql).is_err(), "the database accepted: {sql}");
    }
    Ok(())
}

/// A house where everything that an agent signs was done, with a worker that left a jot.
fn signed_by_all() -> Outcome<Node> {
    let mut a = Node::of("pat")?;
    a.store.add_agent("wil", AgentKind::Worker, false, &[])?;
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    a.sql(&tasks::task("home-c3d4", "Buy a disk", "ana"))?;
    a.sql(&tasks::step("home-a1b2", "ana", "take"))?;
    a.sql("INSERT INTO task_note (task, author, text) VALUES ('home-a1b2', 'ana', 'halfway')")?;
    a.sql("INSERT INTO task_after (task, earlier, agent, reason) VALUES ('home-c3d4', 'home-a1b2', 'ana', 'it needs it')")?;
    let first = a.save("Retries", "Three")?;
    let second = a.replace(&[first], "Retries five")?;
    let third = a.save("Queues", "Two")?;
    a.sql(&format!(
        "INSERT INTO link (a, b, agent) VALUES ({second}, {third}, 'ana')"
    ))?;
    a.sql("INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'It is slow')")?;
    a.sql("UPDATE jot SET state = 'accepted', reviewed_by = 'ana'")?;
    Ok(a)
}

// a worker leaves jots and nothing else, also in a package.
#[test]
fn what_a_worker_cannot_do_does_not_come_in_under_its_name() -> TestResult {
    let mut a = signed_by_all()?;
    let mut b = Node::of("pat")?;
    b.save("Its own", "Of b")?;
    let text = a.store.sync_export("pat", None)?.text;
    for (mark, field) in [
        (MEMORY, "owner"),
        (TASK, "created_by"),
        (r#"{"t":"step""#, "agent"),
        (r#"{"t":"note""#, "author"),
        (r#"{"t":"link""#, "agent"),
        (r#"{"t":"replace""#, "agent"),
        (r#""part":"text""#, "agent"),
        (r#""part":"state","value":{"state":"active""#, "holder"),
        (r#""part":"after","value":{"after":[{"#, "agent"),
        (r#""part":"review""#, "by"),
    ] {
        let was = format!(r#""{field}":"ana""#);
        let forged = edited(&text, mark, &was, &format!(r#""{field}":"wil""#))?;
        refused(&mut b, &forged, "'wil' is a worker in this house")?;
    }
    b.store.sync_import("pat", &text)?;
    cross(&mut b, &mut a)?;
    assert_eq!(a.holds()?, b.holds()?);
    Ok(())
}

// a description is read whole at the start of every session, so its limits hold for one that arrives too.
#[test]
fn a_description_over_its_limits_does_not_come_in() -> TestResult {
    let (mut a, mut b, _) = sender()?;
    a.sql("UPDATE drawer SET description = 'What it holds', description_by = 'ana', description_at = '2026-01-01T00:00:00.000Z' WHERE id = 'app'")?;
    let text = a.store.sync_export("pat", None)?.text;
    for long in ["x".repeat(500), r"a\nb\nc\nd".to_owned()] {
        let forged = edited(&text, r#"{"t":"drawer""#, "What it holds", &long)?;
        refused(&mut b, &forged, "a description")?;
    }
    b.store.sync_import("pat", &text)?;
    assert_eq!(
        b.column("SELECT description FROM drawer WHERE id = 'app'")?,
        ["What it holds"]
    );
    Ok(())
}

// what belongs to a task lives in its drawer, whatever the line of the package says.
#[test]
fn a_memory_comes_into_the_drawer_of_its_task() -> TestResult {
    let (mut a, mut b, _) = sender()?;
    cross(&mut a, &mut b)?;
    a.save_in("", Some("app-a1b2"), ("Later", "Four"))?;
    let since = b
        .store
        .sync_status("pat")?
        .peers
        .first()
        .map(|peer| peer.received.clone());
    let text = a.store.sync_export("pat", since.as_deref())?.text;
    let apart = edited(
        &text,
        r#""title":"Later""#,
        r#""drawer":"app""#,
        r#""drawer":"@personal""#,
    )?;
    b.store.sync_import("pat", &apart)?;
    assert_eq!(
        b.column("SELECT title || ' ' || drawer FROM memory WHERE task IS NOT NULL")?,
        ["Later app", "Retries app"]
    );
    Ok(())
}

// a task hangs from one of its own drawer: one that says another drawer comes in loose, and the status says why.
#[test]
fn a_task_does_not_hang_from_one_of_another_drawer() -> TestResult {
    let (mut a, mut b, _) = sender()?;
    a.sql(&tasks::child(
        "app-c3d4",
        "app-a1b2",
        "Write the reader",
        "ana",
    ))?;
    let text = a.store.sync_export("pat", None)?.text;
    let mark = r#""part":"place","value":{"drawer":"app","parent":""#;
    let apart = edited(&text, mark, r#""drawer":"app""#, r#""drawer":"@home""#)?;
    let report = b.store.sync_import("pat", &apart)?;
    assert_eq!(report.disputes.len(), 1, "{report:?}");
    assert_eq!(
        b.column("SELECT id || ' ' || drawer FROM task WHERE parent IS NULL")?,
        ["app-a1b2 app", "app-c3d4 home"]
    );
    Ok(())
}

// the id of a task may end as the whole id of another one does, and a circle through both is still found.
#[test]
fn a_circle_through_an_id_inside_another_one_is_cut() -> TestResult {
    let (mut a, mut b, mut c) = (Node::of("pat")?, Node::of("pat")?, Node::of("pat")?);
    a.store.add_drawer("app", "projects/app", None)?;
    a.store.add_drawer("my-app", "projects/my-app", None)?;
    for id in ["my-app-1234", "home-0001", "app-1234"] {
        a.sql(&tasks::task(id, id, "ana"))?;
    }
    cross(&mut a, &mut b)?;
    cross(&mut a, &mut c)?;
    for (node, task, earlier) in [
        (&a, "app-1234", "my-app-1234"),
        (&b, "home-0001", "app-1234"),
        (&c, "my-app-1234", "home-0001"),
    ] {
        node.sql(&format!(
            "INSERT INTO task_after (task, earlier, agent, reason) VALUES ('{task}', '{earlier}', 'ana', 'it needs it')"
        ))?;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cross(&mut a, &mut b)?;
    cross(&mut c, &mut b)?;
    assert_eq!(b.column("SELECT task FROM task_after")?.len(), 2);
    assert_eq!(b.disputes()?.len(), 1);
    Ok(())
}

// the cursor of another node goes in the line that a shell runs there, so what the database holds is read as a cursor.
#[test]
fn a_cursor_that_is_not_one_is_not_handed_out() -> TestResult {
    let (mut a, mut b, _) = sender()?;
    let node = cross(&mut a, &mut b)?.node;
    b.store.sync_reached("pat", &node, "node-a", (None, None))?;
    assert!(b.store.sync_received("pat", "node-a")?.contains('-'));
    b.sql("UPDATE sync_peer SET received = '1-00000000; id'")?;
    let error = b.store.sync_received("pat", "node-a").err();
    assert!(error.is_some_and(|error| error.to_string().contains("is not a cursor")));
    Ok(())
}

// one node moves a tree to another drawer and another one hangs a task from it meanwhile: both end with the same.
#[test]
fn a_task_hung_from_a_tree_that_moved_ends_the_same_in_both() -> TestResult {
    let (mut a, mut b, _) = sender()?;
    cross(&mut a, &mut b)?;
    a.store.relocate(None, "app-a1b2", "home")?;
    b.sql(&tasks::child(
        "app-c3d4",
        "app-a1b2",
        "Write the reader",
        "ana",
    ))?;
    cross(&mut a, &mut b)?;
    cross(&mut b, &mut a)?;
    cross(&mut a, &mut b)?;
    assert_eq!(a.holds()?, b.holds()?);
    assert_eq!(a.disputes()?, b.disputes()?);
    assert_eq!(a.disputes()?.len(), 1);
    assert_eq!(
        a.column("SELECT id || ' ' || drawer FROM task WHERE parent IS NULL")?,
        ["app-a1b2 home", "app-c3d4 app"]
    );
    Ok(())
}
