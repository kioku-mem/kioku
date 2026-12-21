//! What two nodes change apart: both versions are kept, one counts in every node, and the dispute is open until somebody
//! decides it.

#[path = "support/house.rs"]
mod house;
#[path = "support/nodes.rs"]
mod nodes;
#[path = "support/tasks.rs"]
mod tasks;

use nodes::{Node, Outcome, cross};
use tasks::TestResult;

/// Two houses that hold the task `home-a1b2` and the memory it returns.
fn pair() -> Outcome<(Node, Node, i64)> {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.sql(&tasks::task("home-a1b2", "Move the queue", "ana"))?;
    let number = a.save("Retries", "Three")?;
    cross(&mut a, &mut b)?;
    Ok((a, b, number))
}

/// Crosses both ways and checks that the two houses hold the same and have the same disputes open.
fn meet(a: &mut Node, b: &mut Node) -> Outcome<Vec<String>> {
    cross(a, b)?;
    cross(b, a)?;
    cross(a, b)?;
    assert_eq!(a.holds()?, b.holds()?);
    let open = a.disputes()?;
    assert_eq!(open, b.disputes()?);
    Ok(open)
}

// both nodes replace the same memory: the two new ones stay current in both, and the dispute is seen in the status.
#[test]
fn a_memory_replaced_in_two_nodes_keeps_both() -> TestResult {
    let (mut a, mut b, number) = pair()?;
    a.replace(&[number], "Retries five")?;
    b.replace(&[number], "Retries ten")?;
    let report = cross(&mut a, &mut b)?;
    assert_eq!(report.disputes.len(), 1, "{report:?}");
    let open = meet(&mut a, &mut b)?;
    assert_eq!(open.len(), 1);
    for node in [&a, &b] {
        assert_eq!(
            node.column("SELECT title FROM memory WHERE state = 'current'")?,
            ["Retries five", "Retries ten"]
        );
        let status = node.store.sync_status("pat")?;
        let text = kioku_core::render_sync::sync_status_report(&status);
        assert!(text.contains("disputes: 1\n"), "{text}");
        assert!(
            text.contains("Retries five") && text.contains("Retries ten"),
            "{text}"
        );
    }
    Ok(())
}

// replacing both with one memory closes the dispute here and, after a crossing, in the other node.
#[test]
fn one_memory_in_the_place_of_both_closes_the_dispute() -> TestResult {
    let (mut a, mut b, number) = pair()?;
    a.replace(&[number], "Retries five")?;
    b.replace(&[number], "Retries ten")?;
    assert_eq!(meet(&mut a, &mut b)?.len(), 1);
    let both: Vec<i64> = a
        .column("SELECT CAST(id AS TEXT) FROM memory WHERE state = 'current'")?
        .iter()
        .filter_map(|text| text.parse().ok())
        .collect();
    a.replace(&both, "Retries seven")?;
    assert!(a.disputes()?.is_empty());
    assert!(meet(&mut a, &mut b)?.is_empty());
    assert_eq!(
        b.column("SELECT title FROM memory WHERE state = 'current'")?,
        ["Retries seven"]
    );
    Ok(())
}

// each node replaced the two of a dispute by the other one: one of them stays current and nothing is lost.
#[test]
fn a_circle_of_replacements_leaves_one_current() -> TestResult {
    let (mut a, mut b, number) = pair()?;
    let five = a.replace(&[number], "Retries five")?;
    b.replace(&[number], "Retries ten")?;
    meet(&mut a, &mut b)?;
    let find = |node: &Node, title: &str| -> Outcome<String> {
        Ok(node
            .column(&format!(
                "SELECT CAST(id AS TEXT) FROM memory WHERE title = '{title}'"
            ))?
            .concat())
    };
    let ten = find(&a, "Retries ten")?;
    a.sql(&format!(
        "INSERT INTO supersession (old, new, agent, reason) VALUES ({five}, {ten}, 'ana', 'ten wins')"
    ))?;
    let (five, ten) = (find(&b, "Retries five")?, find(&b, "Retries ten")?);
    b.sql(&format!(
        "INSERT INTO supersession (old, new, agent, reason) VALUES ({ten}, {five}, 'bo', 'five wins')"
    ))?;
    assert_eq!(meet(&mut a, &mut b)?.len(), 1);
    assert_eq!(
        a.column("SELECT title FROM memory WHERE state = 'current'")?
            .len(),
        1
    );
    assert_eq!(a.column("SELECT title FROM memory")?.len(), 3);
    Ok(())
}

// two nodes edit the text of a task: the newest counts in both and the other one is in the status.
#[test]
fn a_task_edited_in_two_nodes_keeps_both_texts() -> TestResult {
    let (mut a, mut b, _) = pair()?;
    a.sql(&tasks::edit(
        "home-a1b2",
        "ana",
        "clearer",
        "title",
        "'Move the queue to the disk'",
    ))?;
    std::thread::sleep(std::time::Duration::from_millis(5));
    b.sql(&tasks::edit(
        "home-a1b2",
        "ana",
        "clearer",
        "title",
        "'Move the queue to the cloud'",
    ))?;
    let open = meet(&mut a, &mut b)?;
    assert_eq!(open.len(), 1);
    assert_eq!(
        a.column("SELECT title FROM task")?,
        ["Move the queue to the cloud"]
    );
    let status = a.store.sync_status("pat")?;
    let dispute = status.disputes.first().ok_or("no dispute")?;
    assert!(dispute.counts.contains("to the cloud"), "{dispute:?}");
    assert!(
        dispute.others.concat().contains("to the disk"),
        "{dispute:?}"
    );
    b.sql(&tasks::edit(
        "home-a1b2",
        "ana",
        "decided",
        "title",
        "'Move the queue twice'",
    ))?;
    assert!(b.disputes()?.is_empty());
    assert!(meet(&mut a, &mut b)?.is_empty());
    assert_eq!(
        a.column("SELECT title FROM task")?,
        ["Move the queue twice"]
    );
    Ok(())
}

// two nodes change different parts of one task: there is nothing to decide.
#[test]
fn different_parts_of_a_task_do_not_clash() -> TestResult {
    let (mut a, mut b, _) = pair()?;
    a.sql(&tasks::edit(
        "home-a1b2",
        "ana",
        "clearer",
        "title",
        "'Move the queue to the disk'",
    ))?;
    b.sql(&tasks::step("home-a1b2", "bo", "take"))?;
    assert!(meet(&mut a, &mut b)?.is_empty());
    assert_eq!(
        b.column("SELECT title || ' ' || state || ' ' || holder FROM task")?,
        ["Move the queue to the disk active bo"]
    );
    Ok(())
}

// two nodes take one task; it is settled as it is, and the other node learns it.
#[test]
fn a_task_taken_in_two_nodes_is_settled_in_one() -> TestResult {
    let (mut a, mut b, _) = pair()?;
    a.sql(&tasks::step("home-a1b2", "ana", "take"))?;
    b.sql(&tasks::step("home-a1b2", "bo", "take"))?;
    let open = meet(&mut a, &mut b)?;
    let name = open.first().ok_or("no dispute")?;
    let unknown = a.store.sync_settle("pat", "0000000000").err();
    assert!(unknown.is_some_and(|e| e.to_string().contains("no open dispute")));
    let held = a.holds()?;
    a.store.sync_settle("pat", name)?;
    assert_eq!(held, a.holds()?);
    assert!(meet(&mut a, &mut b)?.is_empty());
    assert_eq!(a.column("SELECT action FROM task_step")?, ["take", "take"]);
    Ok(())
}

// a memory replaced in two nodes may stay with both: the settled dispute does not come back.
#[test]
fn a_settled_memory_dispute_does_not_come_back() -> TestResult {
    let (mut a, mut b, number) = pair()?;
    a.replace(&[number], "Retries five")?;
    b.replace(&[number], "Retries ten")?;
    let open = meet(&mut a, &mut b)?;
    b.store
        .sync_settle("pat", open.first().ok_or("no dispute")?)?;
    assert!(meet(&mut a, &mut b)?.is_empty());
    assert_eq!(
        a.column("SELECT title FROM memory WHERE state = 'current'")?
            .len(),
        2
    );
    Ok(())
}

// one node hangs a task from another and the other node does the opposite: no circle is left, and both nodes agree.
#[test]
fn two_tasks_hung_from_each_other_leave_no_circle() -> TestResult {
    let (mut a, mut b, _) = pair()?;
    a.sql(&tasks::task("home-c3d4", "Buy a disk", "ana"))?;
    meet(&mut a, &mut b)?;
    a.store
        .move_task("ana", "home-a1b2", "home-c3d4", "it goes there", None)?;
    b.store
        .move_task("ana", "home-c3d4", "home-a1b2", "it goes there", None)?;
    assert_eq!(meet(&mut a, &mut b)?.len(), 1);
    assert_eq!(
        a.column("SELECT id FROM task WHERE parent IS NULL")?.len(),
        1
    );
    Ok(())
}

// the same with the order of two tasks.
#[test]
fn two_tasks_put_after_each_other_leave_no_circle() -> TestResult {
    let (mut a, mut b, _) = pair()?;
    a.sql(&tasks::task("home-c3d4", "Buy a disk", "ana"))?;
    meet(&mut a, &mut b)?;
    let after = |task: &str, earlier: &str| {
        format!(
            "INSERT INTO task_after (task, earlier, agent, reason) VALUES ('{task}', '{earlier}', 'ana', 'it needs it')"
        )
    };
    a.sql(&after("home-a1b2", "home-c3d4"))?;
    b.sql(&after("home-c3d4", "home-a1b2"))?;
    assert_eq!(meet(&mut a, &mut b)?.len(), 1);
    assert_eq!(a.column("SELECT task FROM task_after")?.len(), 1);
    Ok(())
}

// three nodes edit one task without seeing each other: each crossing goes its own way and all end with the same.
#[test]
fn three_versions_made_apart_end_the_same_in_the_three() -> TestResult {
    let (mut a, mut b, _) = pair()?;
    let mut c = Node::of("pat")?;
    cross(&mut b, &mut c)?;
    for (node, title) in [(&a, "One"), (&b, "Two"), (&c, "Three")] {
        node.sql(&tasks::edit(
            "home-a1b2",
            "ana",
            "clearer",
            "title",
            &format!("'{title}'"),
        ))?;
    }
    for _ in 0..2 {
        cross(&mut a, &mut b)?;
        cross(&mut b, &mut c)?;
        cross(&mut c, &mut a)?;
    }
    assert_eq!(a.holds()?, b.holds()?);
    assert_eq!(b.holds()?, c.holds()?);
    assert_eq!(a.disputes()?.len(), 1);
    assert_eq!(a.disputes()?, c.disputes()?);
    Ok(())
}
