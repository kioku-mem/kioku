//! Three houses that cross their memory: what one learns reaches the others through the one between them, once.

#[path = "support/house.rs"]
mod house;
#[path = "support/nodes.rs"]
mod nodes;
#[path = "support/tasks.rs"]
mod tasks;

use nodes::{Node, cross, new_rows};
use tasks::TestResult;

// node-a crosses with node-b, node-b with node-c and node-c with node-a: all of them end with the same.
#[test]
fn what_one_node_learns_reaches_all_through_the_others() -> TestResult {
    let (mut a, mut b, mut c) = (Node::of("pat")?, Node::of("pat")?, Node::of("pat")?);
    a.store.add_drawer("app", "projects/app", None)?;
    a.sql(&tasks::task("app-a1b2", "Move the queue", "ana"))?;
    a.sql(&tasks::child(
        "app-c3d4",
        "app-a1b2",
        "Write the reader",
        "ana",
    ))?;
    a.sql(&tasks::step("app-a1b2", "ana", "take"))?;
    let first = a.save_in("app", None, ("The queue keeps order", "By key"))?;
    a.save_in("", Some("app-a1b2"), ("The reader starts last", "It waits"))?;
    let report = cross(&mut a, &mut b)?;
    assert_eq!(report.drawers, ["app"], "{report:?}");
    assert!(
        report.renamed.is_empty() && report.disputes.is_empty(),
        "{report:?}"
    );
    assert_eq!(a.holds()?, b.holds()?);

    b.replace(&[first], "The queue keeps order in a partition")?;
    b.sql(&tasks::park("app-a1b2", "ana", "The reader is left"))?;
    b.sql(&tasks::task("home-e5f6", "Buy a disk", "bo"))?;
    b.save("Backups run at night", "At three")?;
    cross(&mut b, &mut c)?;
    assert_eq!(b.holds()?, c.holds()?);

    c.save("The printer is on the second floor", "By the door")?;
    let back = cross(&mut c, &mut a)?;
    assert!(back.disputes.is_empty(), "{back:?}");
    assert_eq!(c.holds()?, a.holds()?);
    cross(&mut a, &mut b)?;
    assert_eq!(a.holds()?, b.holds()?);
    for node in [&a, &b, &c] {
        assert!(node.disputes()?.is_empty());
        let titles = node.column("SELECT title FROM memory")?;
        assert_eq!(titles.len(), 5, "{titles:?}");
        assert_eq!(node.column("SELECT id FROM task")?.len(), 3);
    }
    Ok(())
}

// when the three have crossed, one more turn brings nothing to any of them.
#[test]
fn a_ring_comes_to_rest() -> TestResult {
    let (mut a, mut b, mut c) = (Node::of("pat")?, Node::of("pat")?, Node::of("pat")?);
    a.save("One", "In a")?;
    b.save("Two", "In b")?;
    c.save("Three", "In c")?;
    for _ in 0..2 {
        cross(&mut a, &mut b)?;
        cross(&mut b, &mut c)?;
        cross(&mut c, &mut a)?;
    }
    for turn in [
        cross(&mut a, &mut b)?,
        cross(&mut b, &mut c)?,
        cross(&mut c, &mut a)?,
    ] {
        assert_eq!(new_rows(&turn), 0, "{turn:?}");
        assert_eq!(turn.before, turn.after);
    }
    assert_eq!(a.holds()?, b.holds()?);
    assert_eq!(b.holds()?, c.holds()?);
    Ok(())
}

// the same package twice changes nothing the second time, and neither does a whole one of what is already known.
#[test]
fn a_package_brought_twice_changes_nothing() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    a.save("One", "In a")?;
    let package = a.store.sync_export("pat", None)?;
    assert_eq!(package, a.store.sync_export("pat", None)?);
    assert!(new_rows(&b.store.sync_import("pat", &package.text)?) > 0);
    let held = b.holds()?;
    let list = b.column("SELECT gid FROM sync_row")?;
    let again = b.store.sync_import("pat", &package.text)?;
    assert_eq!(new_rows(&again), 0, "{again:?}");
    assert_eq!(again.before, again.after);
    assert_eq!(held, b.holds()?);
    assert_eq!(list, b.column("SELECT gid FROM sync_row")?);
    Ok(())
}

// two houses that gave the same number and the same id to different things keep both, and the references follow.
#[test]
fn a_number_or_an_id_that_is_taken_changes_for_the_one_that_arrives() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    b.sql(&tasks::task("home-a1b2", "Buy a disk", "bo"))?;
    a.save_in("", Some("home-a1b2"), ("One", "In a"))?;
    b.save("Two", "In b")?;
    let report = cross(&mut a, &mut b)?;
    assert_eq!(report.renumbered, 1, "{report:?}");
    let [(was, id)] = report.renamed.as_slice() else {
        return Err(format!("{report:?}").into());
    };
    assert_eq!(was, "home-a1b2");
    assert_eq!(
        b.column("SELECT task || ' ' || title FROM memory WHERE task IS NOT NULL")?,
        [format!("{id} One")]
    );
    cross(&mut b, &mut a)?;
    assert_eq!(a.holds()?, b.holds()?);
    Ok(())
}

// the rules of the database are on again after an import, and what it brought is found by a search.
#[test]
fn what_arrives_is_searched_and_ruled_as_the_rest() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    a.save("Partition count", "Twelve")?;
    cross(&mut a, &mut b)?;
    let found = b.column(
        "SELECT m.title FROM memory_fts AS f JOIN memory AS m ON m.id = f.rowid WHERE memory_fts MATCH 'partition'",
    )?;
    assert_eq!(found, ["Partition count"]);
    let tasks = b.column("SELECT task FROM task_fts WHERE task_fts MATCH 'queue'")?;
    assert_eq!(tasks, ["home-a1b2"]);
    b.sql("INSERT INTO memory_fts (memory_fts, rank) VALUES ('integrity-check', 1)")?;
    assert!(b.sql("DELETE FROM memory").is_err());
    assert!(b.sql("UPDATE memory SET title = 'Other'").is_err());
    let next = b.save("After", "The import")?;
    assert_eq!(next, 2);
    Ok(())
}

// a task that was worked on in two nodes tells what happened in the order in which it happened.
#[test]
fn the_history_of_a_task_is_told_by_its_hours() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    cross(&mut a, &mut b)?;
    let wait = || std::thread::sleep(std::time::Duration::from_millis(5));
    let note = |text: &str| {
        format!("INSERT INTO task_note (task, author, text) VALUES ('home-a1b2', 'ana', '{text}')")
    };
    wait();
    a.sql(&note("first"))?;
    wait();
    b.sql(&note("second"))?;
    cross(&mut a, &mut b)?;
    let told: Vec<String> = b
        .store
        .task_history("pat", "home-a1b2")?
        .events
        .into_iter()
        .filter(|event| event.action == "noted")
        .map(|event| event.detail)
        .collect();
    assert_eq!(told, ["first", "second"]);
    Ok(())
}

// what the list says of a row is not changed by hand: the other nodes already have it.
#[test]
fn the_list_of_what_crossed_is_kept() -> TestResult {
    let mut a = Node::of("pat")?;
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    a.store.sync_export("pat", None)?;
    for sql in [
        "DELETE FROM sync_row",
        "UPDATE sync_row SET local = '9'",
        "DELETE FROM sync_version",
        "UPDATE sync_version SET agent = 'bo'",
        "UPDATE meta SET value = 'mine' WHERE key = 'node_id'",
    ] {
        assert!(a.sql(sql).is_err(), "the database accepted: {sql}");
    }
    Ok(())
}

// a house and its copy cross as two nodes once the copy has an id of its own, and nothing is there twice.
#[test]
fn a_copy_of_a_house_is_a_node_when_it_has_its_own_id() -> TestResult {
    let mut a = Node::of("pat")?;
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    a.save("One", "In a")?;
    let mut b = a.copied()?;
    let refused = cross(&mut a, &mut b)
        .err()
        .map_or_default(|e| e.to_string());
    assert!(refused.contains("kioku sync new-node"), "{refused}");
    b.store.sync_new_node("pat")?;
    b.save("Two", "In b")?;
    a.sql(&tasks::step("home-a1b2", "ana", "take"))?;
    let report = cross(&mut a, &mut b)?;
    assert!(report.disputes.is_empty(), "{report:?}");
    cross(&mut b, &mut a)?;
    assert_eq!(a.holds()?, b.holds()?);
    assert_eq!(
        b.column("SELECT title || ' ' || state FROM task")?,
        ["Move the queue active"]
    );
    assert_eq!(a.column("SELECT title FROM memory")?, ["One", "Two"]);
    Ok(())
}

/// Checks that each index of the memories holds the ones in its state, and says how many each one finds for a word.
fn indexed(node: &Node, word: &str) -> nodes::Outcome<[usize; 3]> {
    let mut found = [0; 3];
    for (index, count) in ["memory_fts", "memory_superseded_fts", "memory_archived_fts"]
        .iter()
        .zip(&mut found)
    {
        node.sql(&format!(
            "INSERT INTO {index} ({index}, rank) VALUES ('integrity-check', 1)"
        ))?;
        *count = node
            .column(&format!(
                "SELECT CAST(rowid AS TEXT) FROM {index} WHERE {index} MATCH '{word}'"
            ))?
            .len();
    }
    Ok(found)
}

// an import writes with the rules off, and each memory still ends in the index of its state: when it arrives, when it is
// replaced later, when it was put away, and when a fork leaves two of them current.
#[test]
fn what_arrives_goes_to_the_index_of_its_state() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    let first = a.save("Partition count", "Twelve")?;
    let cold = a.save("Partition drawing", "On paper")?;
    a.sql("DROP TRIGGER memory_keep")?;
    a.sql(&format!(
        "UPDATE memory SET state = 'archived' WHERE id = {cold}"
    ))?;
    cross(&mut a, &mut b)?;
    assert_eq!(indexed(&b, "partition")?, [1, 0, 1]);

    a.replace(&[first], "Partition count by key")?;
    cross(&mut a, &mut b)?;
    assert_eq!(indexed(&a, "partition")?, [1, 1, 1]);
    assert_eq!(indexed(&b, "partition")?, [1, 1, 1]);

    let base = a.save("Fork", "Here")?;
    cross(&mut a, &mut b)?;
    a.replace(&[base], "Fork of one")?;
    b.replace(&[base], "Fork of two")?;
    cross(&mut a, &mut b)?;
    cross(&mut b, &mut a)?;
    assert_eq!(indexed(&a, "fork")?, [2, 1, 0]);
    assert_eq!(indexed(&b, "fork")?, [2, 1, 0]);
    Ok(())
}

fn note_in(node: &Node, task: &str, title: &str) -> nodes::Outcome<()> {
    node.sql(&format!(
        "INSERT INTO memory (drawer, kind, title, body, owner, task) \
         VALUES ('home', 'task', '{title}', 'some body', 'ana', '{task}')"
    ))
}

// a closing that arrives puts away in this house what it put away in the other one, except what somebody still needs, and
// the jots it discarded arrive discarded.
#[test]
fn a_closing_that_arrives_archives_the_memories_of_the_task() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    note_in(&a, "home-a1b2", "Cobalt progress")?;
    note_in(&a, "home-a1b2", "Cobalt rule")?;
    note_in(&a, "home-a1b2", "Cobalt reason")?;
    a.save_in("", Some("home-a1b2"), ("Cobalt lesson", "It waits"))?;
    a.sql("INSERT INTO jot (drawer, author, text, task) VALUES ('home', 'ana', 'a clue', 'home-a1b2')")?;
    cross(&mut a, &mut b)?;
    assert_eq!(indexed(&b, "cobalt")?, [4, 0, 0]);

    // the pin and the closing cross together.
    a.sql("INSERT INTO pin (memory, paper, agent) SELECT id, 'docs/rules.md', 'ana' FROM memory WHERE title = 'Cobalt rule'")?;
    a.sql(
        "INSERT INTO task (id, drawer, title, why, created_by, decision) \
         SELECT 'home-c3d4', 'home', 'Live work', 'Because it is needed', 'ana', id FROM memory WHERE title = 'Cobalt reason'",
    )?;
    a.sql(&tasks::finish("home-a1b2", "ana", "It works"))?;
    cross(&mut a, &mut b)?;
    assert_eq!(indexed(&a, "cobalt")?, [3, 0, 1]);
    assert_eq!(a.holds()?, b.holds()?);
    assert_eq!(indexed(&b, "cobalt")?, indexed(&a, "cobalt")?);
    assert_eq!(
        b.column("SELECT state || ' ' || reviewed_by FROM jot")?,
        ["discarded ana"]
    );
    assert!(b.disputes()?.is_empty(), "{:?}", b.disputes()?);
    Ok(())
}

// two houses write in one task and one of them closes it: what the other had written is put away when the closing arrives,
// and what arrives for a task that is already closed is put away too.
#[test]
fn what_meets_a_closed_task_is_archived_in_both_houses() -> TestResult {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    cross(&mut a, &mut b)?;
    note_in(&b, "home-a1b2", "Cobalt of the other house")?;
    a.sql(&tasks::finish("home-a1b2", "ana", "It works"))?;
    cross(&mut b, &mut a)?;
    assert_eq!(indexed(&a, "cobalt")?, [0, 0, 1]);
    cross(&mut a, &mut b)?;
    assert_eq!(indexed(&b, "cobalt")?, [0, 0, 1]);
    assert_eq!(a.holds()?, b.holds()?);
    assert_eq!(new_rows(&cross(&mut a, &mut b)?), 0);
    Ok(())
}
