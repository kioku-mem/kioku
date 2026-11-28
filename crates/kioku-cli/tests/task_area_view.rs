//! Areas seen from the other commands: `show` says it is an area, `idle` does not ask about it, and the work that a
//! proof answers is the one under the area and not the whole area.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/quiet.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{open, open_child, opened_id, ready, refused, said, state, text};

// the card of an area starts with `<id> | area | <title>`, also when it is closed or became one by an edit; a task
// does not say it, and neither does what hangs from an area.
#[test]
fn show_says_that_an_area_is_one() -> TestResult {
    let (sandbox, _) = ready()?;
    let billing = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Every invoice gets paid",
            "--name",
            "Billing",
            "--why",
            "x",
            "--description",
            "docs/billing.md",
        ],
    )?);
    let late = open_child(&sandbox, "ana", &billing, "Collect october bills")?;
    let card = said(&sandbox, "bo", 0, &["show", &billing])?;
    assert_eq!(
        card.stdout.lines().next(),
        Some(format!("{billing} | area | Every invoice gets paid").as_str())
    );
    for line in [
        "state: open",
        "name: Billing",
        "description: docs/billing.md",
    ] {
        assert!(
            card.stdout.lines().any(|found| found == line),
            "{line}: {card:?}"
        );
    }
    assert!(
        card.stdout
            .contains(&format!("child {late} | open | Collect october bills")),
        "{card:?}"
    );
    let child = said(&sandbox, "bo", 0, &["show", &late])?;
    assert_eq!(
        child.stdout.lines().next(),
        Some(format!("{late} | Collect october bills").as_str())
    );
    assert!(!child.stdout.contains("area"), "{child:?}");
    let farm = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "Fields",
            "--name",
            "Farm",
            "Keep the fields",
        ],
    )?;
    let farm = opened_id(&farm);
    assert_eq!(
        said(&sandbox, "bo", 0, &["show", &farm])?
            .stdout
            .lines()
            .next(),
        Some(format!("{farm} | Keep the fields").as_str())
    );
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &farm, "--area", "--reason", "A department"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &farm, "--abandoned", "--reason", "Sold"],
    )?;
    let closed = said(&sandbox, "bo", 0, &["show", &farm])?;
    assert_eq!(
        closed.stdout.lines().next(),
        Some(format!("{farm} | area | Keep the fields").as_str())
    );
    assert!(
        closed.stdout.lines().any(|line| line == "state: closed"),
        "{closed:?}"
    );
    Ok(())
}

// the quiet tasks are the tasks that hang from an area, and never the area, even when it is the quietest; asking is
// the business of the tasks.
#[test]
fn idle_does_not_ask_about_an_area() -> TestResult {
    let (sandbox, _) = ready()?;
    let raw = sandbox.raw()?;
    raw.execute_batch(
        "DROP TRIGGER IF EXISTS task_opened_event; DROP TRIGGER IF EXISTS event_dated_by_database",
    )?;
    let past = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-30 days')";
    raw.execute_batch(&format!(
        "INSERT INTO task (id, drawer, title, why, created_by, created_at, area, name) VALUES ('home-aaaa', 'home', 'Every invoice gets paid', 'x', 'ana', {past}, 1, 'Billing');
         INSERT INTO task (id, drawer, parent, title, why, created_by, created_at) VALUES ('home-bbbb', 'home', 'home-aaaa', 'Collect october bills', 'x', 'ana', {past});
         INSERT INTO event (at, agent, action, task) VALUES ({past}, 'ana', 'opened', 'home-aaaa');
         INSERT INTO event (at, agent, action, task) VALUES ({past}, 'ana', 'opened', 'home-bbbb');"
    ))?;
    let out = said(&sandbox, "ana", 0, &["idle"])?;
    assert!(
        out.stdout.starts_with("idle tasks: 1 in drawer home"),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("home-bbbb | open | Collect october bills | quiet 30 days"),
        "{out:?}"
    );
    assert!(
        !out.stdout.contains("home-aaaa") && !out.stdout.contains("Billing"),
        "{out:?}"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT CAST(count(*) AS TEXT) FROM event WHERE task = 'home-aaaa' AND action = 'asked'"
        )?,
        "0"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT CAST(count(*) AS TEXT) FROM event WHERE task = 'home-bbbb' AND action = 'asked'"
        )?,
        "1"
    );
    Ok(())
}

// the work of a task is its highest ancestor that is not an area: what a proof says about a task of another work under
// the same area does not stop the close, and inside the same work it does.
#[test]
fn the_work_of_a_task_stops_below_its_area() -> TestResult {
    let (sandbox, _) = ready()?;
    let area = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Keep the fields producing",
            "--name",
            "Farm",
            "--why",
            "x",
        ],
    )?);
    let roof = open_child(&sandbox, "ana", &area, "Mend the barn roof")?;
    let soil = open_child(&sandbox, "ana", &area, "Plow the north field")?;
    let seed = open_child(&sandbox, "ana", &soil, "Order the seed")?;
    let tiles = open_child(&sandbox, "ana", &roof, "Replace the tiles")?;
    let proof = save(
        &sandbox,
        &tiles,
        "Roof tiles",
        &format!("This answers {seed} and nothing else"),
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &tiles,
            "--done",
            "--proof",
            &proof,
            "--reason",
            "Tiles replaced",
        ],
    )?;
    assert_eq!(state(&sandbox, &seed)?, "open -");
    let beams = open_child(&sandbox, "ana", &roof, "Check the beams")?;
    let nails = open_child(&sandbox, "ana", &roof, "Hammer the nails")?;
    let proof = save(
        &sandbox,
        &nails,
        "Nail shelf",
        &format!("Hammered in, then {beams} is rechecked"),
    )?;
    let out = refused(
        &sandbox,
        "ana",
        4,
        &[
            "close",
            &nails,
            "--done",
            "--proof",
            &proof,
            "--reason",
            "Nails hammered",
        ],
    )?;
    assert!(
        out.stderr.contains(&format!("not closed {nails} |"))
            || out.stdout.contains(&format!("not closed {nails} |")),
        "{out:?}"
    );
    assert!(
        out.stderr.contains(&beams) || out.stdout.contains(&beams),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &nails)?, "open -");
    let _ = open(&sandbox, "ana", "Plan the harvest")?;
    Ok(())
}

fn save(
    sandbox: &harness::Sandbox,
    task: &str,
    title: &str,
    body: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &["save", "--task", task, "--kind", "lesson", title, body],
    )?;
    Ok(out
        .stdout
        .trim_start_matches("saved #")
        .split(' ')
        .next()
        .unwrap_or_default()
        .to_owned())
}
