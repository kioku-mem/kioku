//! The turn to write of `kioku wire`: the order takes the turn before it reads what it decides on, looks at the similar things and
//! writes in that same turn, so that whoever comes second uses the thing that exists, or stops for the similar one, and the database
//! never says that it is locked.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;
#[path = "support/stopping.rs"]
mod stopping;

use harness::{Out, TestResult};
use seeing::Seeing;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Holds the turn to write for a second and a half after running `sql`, and runs `order` while it is held; gives what `order` said
/// and how long it took.
fn while_held(
    house: &Seeing,
    sql: &str,
    order: &[&str],
    memory: i64,
) -> Result<(Out, Duration), String> {
    let (ready, wait) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let holder = scope.spawn(move || -> Result<(), String> {
            let conn = house.sandbox.raw().map_err(|e| e.to_string())?;
            conn.busy_timeout(Duration::from_secs(20))
                .map_err(|e| e.to_string())?;
            conn.execute_batch("BEGIN IMMEDIATE")
                .map_err(|e| e.to_string())?;
            conn.execute_batch(sql).map_err(|e| e.to_string())?;
            ready.send(()).map_err(|e| e.to_string())?;
            thread::sleep(Duration::from_millis(1500));
            conn.execute_batch("COMMIT").map_err(|e| e.to_string())
        });
        wait.recv().map_err(|e| e.to_string())?;
        let start = Instant::now();
        let out = house
            .wire_out("bo", memory, order)
            .map_err(|e| e.to_string())?;
        let took = start.elapsed();
        holder
            .join()
            .map_err(|_| "the holder panicked".to_owned())??;
        Ok((out, took))
    })
}

// another writer makes the same thing while this order waits for the turn: this order uses it, with status 0, and the thing is
// the one of whoever came first.
#[test]
fn whoever_comes_second_uses_the_thing_that_exists() -> Result<(), String> {
    let house = Seeing::new().map_err(|e| e.to_string())?;
    let memory = house
        .save("bo", "app", "Notes")
        .map_err(|e| e.to_string())?;
    let (out, took) = while_held(
        &house,
        "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('app', 'Hoist Crane', 'hoist crane', 'machine', 'ana')",
        &["--thing", "Hoist Crane:machine"],
        memory,
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .contains("  thing Hoist Crane | used | machine\n"),
        "{out:?}"
    );
    assert!(
        took >= Duration::from_secs(1),
        "the order did not wait: {took:?}"
    );
    let count = house.things_in("app").map_err(|e| e.to_string())?;
    assert_eq!(count, "1");
    let agent = house
        .cell("SELECT agent FROM thing")
        .map_err(|e| e.to_string())?;
    assert_eq!(agent, "ana");
    Ok(())
}

// another writer makes a similar thing or the same name with another kind while this order waits: the order looks at the similar
// things last, so it stops, and nothing of it is written; repeated with `--new` it makes the thing.
#[test]
fn a_similar_thing_made_while_waiting_stops_the_order() -> Result<(), String> {
    let house = Seeing::new().map_err(|e| e.to_string())?;
    let memory = house
        .save("bo", "app", "Notes")
        .map_err(|e| e.to_string())?;
    for (name, plain, kind, ask) in [
        ("Hoist Lift", "hoist lift", "machine", "Hoist Lifts:machine"),
        ("Hoist Gear", "hoist gear", "program", "Hoist Gear:machine"),
    ] {
        let sql = format!(
            "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('app', '{name}', '{plain}', '{kind}', 'ana')"
        );
        let mentions = house
            .cell("SELECT count(*) FROM mention")
            .map_err(|e| e.to_string())?;
        let (out, _) = while_held(&house, &sql, &["--thing", ask], memory)?;
        assert_eq!(out.code, 4, "{out:?}");
        assert!(out.stdout.starts_with("stopped before wiring #"), "{out:?}");
        assert!(
            out.stdout
                .contains(&format!("    like {name} | {kind} | drawer app\n")),
            "{out:?}"
        );
        assert!(out.stderr.is_empty(), "{out:?}");
        assert_eq!(
            house
                .cell("SELECT count(*) FROM mention")
                .map_err(|e| e.to_string())?,
            mentions
        );
        house
            .wired("bo", memory, &["--thing", ask, "--new"])
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(house.things_in("app").map_err(|e| e.to_string())?, "4");
    Ok(())
}

/// A drawer and a memory of its own for a round.
fn round(house: &Seeing, number: usize) -> Result<(String, i64), String> {
    let drawer = format!("round{number}");
    house
        .sandbox
        .add_drawer(&drawer, &format!("projects/{drawer}"))
        .map_err(|e| e.to_string())?;
    let memory = house
        .save("bo", &drawer, "Round notes")
        .map_err(|e| e.to_string())?;
    Ok((drawer, memory))
}

/// Runs two orders at once, each as its own agent, and gives their results.
fn both(house: &Seeing, memory: i64, first: &str, second: &str) -> Result<(Out, Out), String> {
    thread::scope(|scope| {
        let one = scope.spawn(|| {
            house
                .wire_out("bo", memory, &["--thing", first])
                .map_err(|e| e.to_string())
        });
        let two = scope.spawn(|| {
            house
                .wire_out("ana", memory, &["--thing", second])
                .map_err(|e| e.to_string())
        });
        let one = one.join().map_err(|_| "a thread panicked".to_owned())??;
        let two = two.join().map_err(|_| "a thread panicked".to_owned())??;
        Ok((one, two))
    })
}

// two orders at once with the same thing: both are done, one makes the thing and the other uses it, and one thing and one mention stay.
#[test]
fn two_orders_at_once_with_the_same_thing_are_both_done() -> Result<(), String> {
    let house = Seeing::new().map_err(|e| e.to_string())?;
    for (number, name) in ["Rail Alpha", "Rail Bravo", "Rail Charlie", "Rail Delta"]
        .iter()
        .enumerate()
    {
        let (drawer, memory) = round(&house, number)?;
        let ask = format!("{name}:machine");
        let (one, two) = both(&house, memory, &ask, &ask)?;
        assert_eq!((one.code, two.code), (0, 0), "{one:?} {two:?}");
        let said = format!("{}{}", one.stdout, two.stdout);
        assert_eq!(said.matches("| new |").count(), 1, "{said}");
        assert_eq!(said.matches("| used |").count(), 1, "{said}");
        assert_eq!(house.things_in(&drawer).map_err(|e| e.to_string())?, "1");
        assert_eq!(
            house
                .cell(&format!(
                    "SELECT count(*) FROM mention WHERE memory = {memory}"
                ))
                .map_err(|e| e.to_string())?,
            "1"
        );
    }
    Ok(())
}

// two orders at once with two things that look alike: one makes its thing and the other stops, because it looks at the similar
// things in the same turn in which it writes.
#[test]
fn two_orders_at_once_with_two_similar_things_one_makes_and_one_stops() -> Result<(), String> {
    let house = Seeing::new().map_err(|e| e.to_string())?;
    for (number, name) in ["Spar Alpha", "Spar Bravo", "Spar Charlie", "Spar Delta"]
        .iter()
        .enumerate()
    {
        let (drawer, memory) = round(&house, number + 10)?;
        let (one, two) = both(
            &house,
            memory,
            &format!("{name}:machine"),
            &format!("{name}s:machine"),
        )?;
        let codes = (one.code, two.code);
        assert!(codes == (0, 4) || codes == (4, 0), "{one:?} {two:?}");
        let stopped = if one.code == 4 { &one } else { &two };
        assert!(
            stopped.stdout.starts_with("stopped before wiring #"),
            "{stopped:?}"
        );
        assert!(stopped.stderr.is_empty(), "{stopped:?}");
        assert_eq!(house.things_in(&drawer).map_err(|e| e.to_string())?, "1");
        assert_eq!(
            house
                .cell(&format!(
                    "SELECT count(*) FROM mention WHERE memory = {memory}"
                ))
                .map_err(|e| e.to_string())?,
            "1"
        );
    }
    Ok(())
}

// the database is never said to be locked while an order waits for the turn.
#[test]
fn waiting_for_the_turn_does_not_say_the_database_is_locked() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    let (out, _) = while_held(
        &house,
        "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('app', 'Other Thing', 'other thing', 'machine', 'ana')",
        &["--thing", "Zebra Plank:machine"],
        memory,
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.all().to_lowercase().contains("locked"), "{out:?}");
    Ok(())
}
