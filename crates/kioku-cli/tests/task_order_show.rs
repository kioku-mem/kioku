//! What the order shows: the children of a task that wait, the card of a task that goes after others, and the list of
//! what is ready to do now.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ordering.rs"]
mod ordering;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use ordering::{abandon, open_after, put_after};
use placing::open_in;
use tasks::{open, open_child, ready, run, said, take};

const WORDS: [&str; 12] = [
    "Anvil", "Barrel", "Candle", "Dagger", "Ember", "Flint", "Gravel", "Hammer", "Ingot", "Jasper",
    "Kettle", "Lantern",
];

fn earlier_tasks(
    sandbox: &Sandbox,
    count: usize,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut ids = Vec::new();
    for word in WORDS.iter().take(count) {
        ids.push(open(sandbox, "ana", word)?);
    }
    ids.sort_unstable();
    Ok(ids)
}

fn line_of<'a>(out: &'a Out, id: &str) -> &'a str {
    out.stdout
        .lines()
        .find(|line| line.starts_with(&format!("child {id} ")) || line.starts_with(id))
        .unwrap_or_default()
}

// a child that is open and goes after a task that is not closed says so at the end of its line, after the debt; the
// ones that are in progress, parked, free or whose earlier tasks are closed say nothing, and a reopened one says it again.
#[test]
fn a_waiting_child_says_what_it_waits_for_in_the_list_of_its_mother() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, "ana", "Rebuild the shed")?;
    let earlier = open(&sandbox, "ana", "Order the timber")?;
    let waiting = open_child(&sandbox, "ana", &mother, "Raise the walls")?;
    put_after(&sandbox, "ana", &waiting, &earlier)?;
    let free = open_child(&sandbox, "ana", &mother, "Clear the ground")?;
    let debt = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &mother,
            "--debt",
            "--why",
            "Owed",
            "--",
            "Pay the carpenter",
        ],
    )?;
    let debt = tasks::opened_id(&debt);
    put_after(&sandbox, "ana", &debt, &earlier)?;
    let busy = open_child(&sandbox, "ana", &mother, "Dig the footings")?;
    put_after(&sandbox, "ana", &busy, &earlier)?;
    take(&sandbox, "ana", &busy)?;
    let card = said(&sandbox, "bo", 0, &["show", &mother])?;
    assert!(
        line_of(&card, &waiting).ends_with(&format!(" | waits for {earlier}")),
        "{card:?}"
    );
    assert!(
        line_of(&card, &debt).ends_with(&format!(" | debt | waits for {earlier}")),
        "{card:?}"
    );
    assert!(!line_of(&card, &free).contains("waits"), "{card:?}");
    assert!(!line_of(&card, &busy).contains("waits"), "{card:?}");
    abandon(&sandbox, "ana", &earlier)?;
    let card = said(&sandbox, "bo", 0, &["show", &mother])?;
    assert!(!card.stdout.contains("waits"), "{card:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &earlier, "--reason", "Needed after all"],
    )?;
    let card = said(&sandbox, "bo", 0, &["show", &mother])?;
    assert!(line_of(&card, &waiting).contains("waits for"), "{card:?}");
    Ok(())
}

// the line of a child names three tasks at most, in ascending order, and counts the rest.
#[test]
fn a_child_names_three_tasks_it_waits_for_and_counts_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, "ana", "Rebuild the shed")?;
    let many = earlier_tasks(&sandbox, 12)?;
    let refs: Vec<&str> = many.iter().map(String::as_str).collect();
    let child = open_child(&sandbox, "ana", &mother, "Raise the walls")?;
    for earlier in &refs {
        put_after(&sandbox, "ana", &child, earlier)?;
    }
    let card = said(&sandbox, "bo", 0, &["show", &mother])?;
    assert!(
        line_of(&card, &child).ends_with(&format!(
            " | waits for {}, {}, {} and 9 more",
            many[0], many[1], many[2]
        )),
        "{card:?}"
    );
    let few = open_child(&sandbox, "ana", &mother, "Varnish the doors")?;
    for earlier in &refs[..3] {
        put_after(&sandbox, "ana", &few, earlier)?;
    }
    let card = said(&sandbox, "bo", 0, &["show", &mother])?;
    assert!(
        line_of(&card, &few).ends_with(&format!(
            " | waits for {}, {}, {}",
            many[0], many[1], many[2]
        )),
        "{card:?}"
    );
    Ok(())
}

// the card of a task lists the tasks it goes after with their state and title, and says what it waits for only while
// it is open and one of them is not closed; a task without order says nothing of this.
#[test]
fn the_card_of_a_task_lists_what_it_goes_after() -> TestResult {
    let (sandbox, _) = ready()?;
    let (open_one, closed_one) = (
        open(&sandbox, "ana", "Order the timber")?,
        open(&sandbox, "ana", "Buy the nails")?,
    );
    let held_one = open_in(&sandbox, "ana", "app", "Book the crane")?;
    take(&sandbox, "ana", &held_one)?;
    abandon(&sandbox, "ana", &closed_one)?;
    let task = open_after(
        &sandbox,
        "bo",
        "Raise the walls",
        &[&open_one, &closed_one, &held_one],
    )?;
    let card = said(&sandbox, "bo", 0, &["show", &task])?;
    for (id, state, title) in [
        (&open_one, "open", "Order the timber"),
        (&closed_one, "closed", "Buy the nails"),
        (&held_one, "active", "Book the crane"),
    ] {
        assert!(
            card.stdout
                .contains(&format!("after {id} | {state} | {title}\n")),
            "{card:?}"
        );
    }
    let mut waits = [open_one.as_str(), held_one.as_str()];
    waits.sort_unstable();
    assert!(
        card.stdout
            .contains(&format!("waits for: {}, {}\n", waits[0], waits[1])),
        "{card:?}"
    );
    let plain = said(&sandbox, "bo", 0, &["show", &open_one])?;
    assert!(
        !plain.stdout.contains("after") && !plain.stdout.contains("waits"),
        "{plain:?}"
    );
    // held by someone: the order is shown and nothing is waited for by a task that is already going
    take(&sandbox, "bo", &task)?;
    let card = said(&sandbox, "bo", 0, &["show", &task])?;
    assert!(card.stdout.contains("after "), "{card:?}");
    assert!(!card.stdout.contains("waits for"), "{card:?}");
    // all closed: the orders show and nothing is waited for
    let done = open_after(&sandbox, "bo", "Varnish the doors", &[&closed_one])?;
    let card = said(&sandbox, "bo", 0, &["show", &done])?;
    assert!(
        card.stdout
            .contains(&format!("after {closed_one} | closed | Buy the nails")),
        "{card:?}"
    );
    assert!(!card.stdout.contains("waits for"), "{card:?}");
    Ok(())
}

// the card shows ten lines of order at most and counts the rest, and `waits for` names three.
#[test]
fn the_card_shows_ten_orders_and_counts_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    let many = earlier_tasks(&sandbox, 12)?;
    let refs: Vec<&str> = many.iter().map(String::as_str).collect();
    let task = open_after(&sandbox, "bo", "Raise the walls", &refs)?;
    let card = said(&sandbox, "bo", 0, &["show", &task])?;
    let lines = card
        .stdout
        .lines()
        .filter(|line| line.starts_with("after "))
        .count();
    assert_eq!(lines, 10, "{card:?}");
    assert!(card.stdout.contains("2 more after\n"), "{card:?}");
    assert!(
        card.stdout.contains(&format!(
            "waits for: {}, {}, {} and 9 more\n",
            many[0], many[1], many[2]
        )),
        "{card:?}"
    );
    Ok(())
}

// a task that an agent tied to a drawer cannot see is neither named nor counted, and still makes the task wait.
#[test]
fn what_a_tied_viewer_cannot_see_is_not_named_but_still_makes_the_task_wait() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let mother = open_in(&sandbox, "ana", "app", "Ship the app")?;
    let seen = open_in(&sandbox, "ana", "app", "Write the docs")?;
    let hidden = open(&sandbox, "ana", "Secret plan")?;
    let child = open_child(&sandbox, "ana", &mother, "Announce the app")?;
    put_after(&sandbox, "ana", &child, &seen)?;
    put_after(&sandbox, "ana", &child, &hidden)?;
    let only_hidden = open_child(&sandbox, "ana", &mother, "Print the posters")?;
    put_after(&sandbox, "ana", &only_hidden, &hidden)?;
    let card = said(&sandbox, "tia", 0, &["show", &mother])?;
    assert!(
        line_of(&card, &child).ends_with(&format!(" | waits for {seen}")),
        "{card:?}"
    );
    assert!(
        !card.all().contains(&hidden) && !card.all().contains("Secret"),
        "{card:?}"
    );
    let own = said(&sandbox, "tia", 0, &["show", &child])?;
    assert!(
        !own.all().contains(&hidden) && !own.all().contains("Secret"),
        "{own:?}"
    );
    assert!(
        own.stdout
            .contains(&format!("after {seen} | open | Write the docs\n")),
        "{own:?}"
    );
    assert!(
        own.stdout.contains(&format!("waits for: {seen}\n")),
        "{own:?}"
    );
    // every visible earlier task closed: it still waits for the one that is hidden, so it is not ready
    abandon(&sandbox, "ana", &seen)?;
    let list = said(&sandbox, "tia", 0, &["list", "--ready", "--drawer", "app"])?;
    assert!(
        !list.stdout.contains(&child) && !list.stdout.contains(&only_hidden),
        "{list:?}"
    );
    assert!(list.stdout.contains(&mother), "{list:?}");
    abandon(&sandbox, "ana", &hidden)?;
    let list = said(&sandbox, "tia", 0, &["list", "--ready", "--drawer", "app"])?;
    assert!(
        list.stdout.contains(&child) && list.stdout.contains(&only_hidden),
        "{list:?}"
    );
    Ok(())
}

fn ids(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .skip(1)
        .filter_map(|line| line.split(" | ").next().map(str::to_owned))
        .collect()
}

// `list --ready` brings the open tasks that nobody holds and that wait for nothing, in the drawer of the folder, the
// one that `--drawer` names or every drawer with `--all`.
#[test]
fn list_ready_brings_what_can_be_started_now() -> TestResult {
    let (sandbox, _) = ready()?;
    let (earlier, free, held, parked, closed) = (
        open(&sandbox, "ana", "Order the timber")?,
        open(&sandbox, "ana", "Clear the ground")?,
        open(&sandbox, "ana", "Dig the footings")?,
        open(&sandbox, "ana", "Pour the slab")?,
        open(&sandbox, "ana", "Buy the nails")?,
    );
    let waiting = open_after(&sandbox, "bo", "Raise the walls", &[&earlier])?;
    take(&sandbox, "ana", &held)?;
    take(&sandbox, "ana", &parked)?;
    said(&sandbox, "ana", 0, &["park", &parked, "--note", "Later"])?;
    abandon(&sandbox, "ana", &closed)?;
    let after_closed = open_after(&sandbox, "bo", "Varnish the doors", &[&closed])?;
    let out = said(&sandbox, "ana", 0, &["list", "--ready"])?;
    let first = out.stdout.lines().next().unwrap_or_default();
    assert!(first.starts_with("drawer home: ready tasks ("), "{out:?}");
    let mut shown = ids(&out);
    shown.sort();
    let mut expected = vec![earlier.clone(), free.clone(), after_closed.clone()];
    expected.sort();
    assert_eq!(shown, expected, "{out:?}");
    assert!(!out.stdout.contains(&waiting), "{out:?}");
    // the earlier task closes and what waited is ready
    abandon(&sandbox, "ana", &earlier)?;
    let out = said(&sandbox, "ana", 0, &["list", "--ready"])?;
    assert!(ids(&out).contains(&waiting), "{out:?}");
    // another drawer, every drawer
    let in_app = open_in(&sandbox, "ana", "app", "Ship the app")?;
    let out = said(&sandbox, "ana", 0, &["list", "--ready", "--drawer", "app"])?;
    assert!(
        out.stdout.starts_with("drawer app: ready tasks ("),
        "{out:?}"
    );
    assert_eq!(ids(&out), vec![in_app.clone()]);
    let out = said(&sandbox, "ana", 0, &["list", "--ready", "--all"])?;
    assert!(
        out.stdout.starts_with("every drawer: ready tasks ("),
        "{out:?}"
    );
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with(&in_app))
        .unwrap_or_default();
    assert!(line.contains("drawer app"), "{out:?}");
    // a worker may read it
    let out = said(&sandbox, "wil", 0, &["list", "--ready"])?;
    assert!(ids(&out).contains(&free), "{out:?}");
    Ok(())
}

// nothing ready says so; `--ready` does not mix with the state filters or `--by`; `--limit` cuts the list and counts
// what was left out as `list` does.
#[test]
fn list_ready_says_when_nothing_is_ready_and_does_not_mix_with_the_other_filters() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = said(&sandbox, "ana", 0, &["list", "--ready"])?;
    assert!(
        out.stdout
            .lines()
            .next()
            .is_some_and(|first| first.starts_with("drawer home: ready tasks (")),
        "{out:?}"
    );
    assert!(out.stdout.contains("none ready to do now\n"), "{out:?}");
    for option in [["--open"], ["--active"], ["--parked"], ["--closed"]] {
        let out = run(&sandbox, "ana", &["list", "--ready", option[0]])?;
        assert_eq!(out.code, 2, "{out:?}");
        assert!(out.stderr.contains("--ready"), "{out:?}");
    }
    let out = run(&sandbox, "ana", &["list", "--ready", "--by", "bo"])?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stderr.contains("--ready"), "{out:?}");
    let many = earlier_tasks(&sandbox, 5)?;
    let out = said(&sandbox, "ana", 0, &["list", "--ready", "--limit", "2"])?;
    assert_eq!(ids(&out).len(), 3, "{out:?}");
    assert!(
        out.stdout.contains("3 more; show more with --limit <n>"),
        "{out:?}"
    );
    assert_eq!(many.len(), 5);
    Ok(())
}
