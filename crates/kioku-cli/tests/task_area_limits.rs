//! What an area is not and does not do: nobody takes it or hands it over, it stays at the first level, it goes in no
//! order, it is not closed while its topic lives, and it comes back open with no holder.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{open, open_child, opened_id, ready, refused, said, state, text};

fn area(
    sandbox: &harness::Sandbox,
    title: &str,
    name: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &["open", "--area", title, "--name", name, "--why", "x"],
    )?;
    Ok(opened_id(&out))
}

// nobody takes an area or hands it over; a note is left on it; there is no way back from the mark.
#[test]
fn nobody_takes_an_area_or_hands_it_over() -> TestResult {
    let (sandbox, _) = ready()?;
    let billing = area(&sandbox, "Every invoice gets paid", "Billing")?;
    for args in [
        vec!["take", billing.as_str()],
        vec![
            "edit",
            billing.as_str(),
            "--for",
            "bo",
            "--reason",
            "Take it",
        ],
    ] {
        let out = refused(&sandbox, "ana", 1, &args)?;
        assert!(
            out.stderr.contains("an area is not taken"),
            "{args:?}: {out:?}"
        );
    }
    said(
        &sandbox,
        "ana",
        0,
        &["note", &billing, "Bills are paid by transfer"],
    )?;
    assert_eq!(state(&sandbox, &billing)?, "open -");
    Ok(())
}

// an area stays at the first level: no move under a task or another area, and tasks are moved into it.
#[test]
fn an_area_stays_at_the_first_level_and_tasks_move_into_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let billing = area(&sandbox, "Every invoice gets paid", "Billing")?;
    let farm = area(&sandbox, "Keep the fields producing", "Farm")?;
    let work = open(&sandbox, "ana", "Order the workshop")?;
    let step = open_child(&sandbox, "ana", &work, "Collect october bills")?;
    for to in [&work, &farm] {
        let out = refused(
            &sandbox,
            "ana",
            1,
            &["move", &billing, "--to", to, "--reason", "Tuck it away"],
        )?;
        assert!(out.stderr.contains("first level"), "{out:?}");
    }
    let moved = said(
        &sandbox,
        "ana",
        0,
        &["move", &step, "--to", &billing, "--reason", "It is billing"],
    )?;
    assert_eq!(
        moved.stdout.lines().next(),
        Some(format!("moved {step} | from {work} to {billing}").as_str())
    );
    // not even under a task that hangs from it, where the cycle would be what stops any other task
    let out = refused(
        &sandbox,
        "ana",
        1,
        &["move", &billing, "--to", &step, "--reason", "Tuck it away"],
    )?;
    assert!(out.stderr.contains("first level"), "{out:?}");
    Ok(())
}

// an area goes after no task and no task goes after it, whether it is opened or edited.
#[test]
fn an_area_is_in_no_order() -> TestResult {
    let (sandbox, _) = ready()?;
    let billing = area(&sandbox, "Every invoice gets paid", "Billing")?;
    let step = open(&sandbox, "ana", "Collect october bills")?;
    let waiting = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &["open", "--why", "x", "--after", &step, "Pay the carpenter"],
    )?);
    let checks = [
        vec![
            "open",
            "--area",
            "Pay the rent",
            "--name",
            "Rent",
            "--why",
            "x",
            "--after",
            step.as_str(),
        ],
        vec![
            "edit",
            billing.as_str(),
            "--after",
            step.as_str(),
            "--reason",
            "It waits",
        ],
        vec![
            "open",
            "A step after an area",
            "--why",
            "x",
            "--after",
            billing.as_str(),
        ],
        vec![
            "edit",
            waiting.as_str(),
            "--after",
            billing.as_str(),
            "--reason",
            "After it",
        ],
    ];
    for (n, args) in checks.iter().enumerate() {
        let code = if n == 0 { 2 } else { 1 };
        let out = refused(&sandbox, "ana", code, args)?;
        assert!(out.stderr.contains("area"), "{args:?}: {out:?}");
    }
    Ok(())
}

// a step in an order is not made an area, and the way out is named; without the order it is.
#[test]
fn a_step_in_an_order_is_not_made_an_area() -> TestResult {
    let (sandbox, _) = ready()?;
    let step = open(&sandbox, "ana", "Collect october bills")?;
    let waiting = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &["open", "--why", "x", "--after", &step, "Pay the carpenter"],
    )?);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &waiting,
            "--name",
            "Carpenter",
            "--reason",
            "A name",
        ],
    )?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &waiting,
            "--area",
            "--reason",
            "A step is not a department",
        ],
    )?;
    assert!(out.stderr.contains("--drop-after"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &step, "--name", "Bills", "--reason", "A name"],
    )?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &step,
            "--area",
            "--reason",
            "A step is not a department",
        ],
    )?;
    assert!(out.stderr.contains("area"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &waiting,
            "--drop-after",
            &step,
            "--reason",
            "It no longer waits",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &waiting, "--area", "--reason", "A department now"],
    )?;
    Ok(())
}

// an area carries no done-when: not when it is opened, and a step that has one is not made an area.
#[test]
fn an_area_carries_no_done_when() -> TestResult {
    let (sandbox, _) = ready()?;
    let billing = area(&sandbox, "Every invoice gets paid", "Billing")?;
    let out = refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--area",
            "Pay the rent",
            "--name",
            "Rent",
            "--why",
            "x",
            "--done-when",
            "The rent is paid",
        ],
    )?;
    assert!(
        out.stderr.contains("--done-when") && out.stderr.contains("area"),
        "{out:?}"
    );
    let rod = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &billing,
            "--done-when",
            "All are paid",
            "--reason",
            "A way to know",
        ],
    )?;
    assert!(rod.stderr.contains("area"), "{rod:?}");
    assert!(
        !said(&sandbox, "ana", 0, &["show", &billing])?
            .stdout
            .contains("done when")
    );
    said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "x",
            "--name",
            "Paying",
            "--done-when",
            "The invoice is paid",
            "Pay the invoice",
        ],
    )?;
    let step = text(&sandbox, "SELECT id FROM task WHERE done_when IS NOT NULL")?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &step,
            "--area",
            "--reason",
            "A step is not a department",
        ],
    )?;
    assert!(out.stderr.contains("done-when"), "{out:?}");
    Ok(())
}

// an area is not closed while a task of its topic lives, at any level, whatever is said about them; nothing is closed
// by the refusal; with no live task it closes, and it comes back open with no holder.
#[test]
fn an_area_is_closed_only_when_its_topic_has_nothing_alive() -> TestResult {
    let (sandbox, _) = ready()?;
    let billing = area(&sandbox, "Every invoice gets paid", "Billing")?;
    let work = open(&sandbox, "ana", "Order the workshop")?;
    let late = open_child(&sandbox, "ana", &billing, "Collect october bills")?;
    let call = open_child(&sandbox, "ana", &late, "Call the bank")?;
    let close = [
        "close",
        billing.as_str(),
        "--abandoned",
        "--reason",
        "No more bills",
    ];
    let plain = refused(&sandbox, "ana", 1, &close)?;
    assert!(
        plain.stderr.contains(&late) && plain.stderr.contains("area"),
        "{plain:?}"
    );
    let mut all = close.to_vec();
    all.push("--close-children");
    let with_children = refused(&sandbox, "ana", 1, &all)?;
    assert!(
        with_children.stderr.contains(&late) && with_children.stderr.contains("area"),
        "{with_children:?}"
    );
    let mut elsewhere = close.to_vec();
    elsewhere.extend(["--children-to", work.as_str()]);
    let moved = refused(&sandbox, "ana", 1, &elsewhere)?;
    assert!(moved.stderr.contains("area"), "{moved:?}");
    assert_eq!(state(&sandbox, &late)?, "open -");
    assert_eq!(state(&sandbox, &call)?, "open -");
    for id in [&call, &late] {
        said(
            &sandbox,
            "ana",
            0,
            &["close", id, "--abandoned", "--reason", "Paid"],
        )?;
    }
    said(&sandbox, "ana", 0, &close)?;
    assert_eq!(state(&sandbox, &billing)?, "closed ana");
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &billing, "--reason", "The bills came back"],
    )?;
    assert_eq!(state(&sandbox, &billing)?, "open -");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT CAST(area AS TEXT) FROM task WHERE id = '{billing}'")
        )?,
        "1"
    );
    // a closed area leaves its name, and it cannot come back while another area has it
    said(
        &sandbox,
        "ana",
        0,
        &["close", &billing, "--abandoned", "--reason", "Again"],
    )?;
    let other = area(&sandbox, "Invoices", "Billing")?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &["reopen", &billing, "--reason", "Back"],
    )?;
    assert!(
        out.stderr.contains("already") && out.stderr.contains(&other),
        "{out:?}"
    );
    Ok(())
}
