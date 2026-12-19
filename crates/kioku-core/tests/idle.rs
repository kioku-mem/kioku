//! The quiet tasks: which live tasks stopped moving for more than a number of days, what moves a task, when the
//! question about a task is written and when it comes back.
//!
//! The library takes the hour as an argument, so a test can ask for a day that has not come. The questions are written
//! with the date of the database, so the tests that need an old question write it by hand in a throwaway house.

#[path = "support/house.rs"]
mod house;
#[path = "support/idle.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use kioku_core::search::Scope;
use kioku_core::{IdleTasks, Store};
use quiet::{ids, later, look, old_event, old_question, old_task, quiet_house, sorted};
use tasks::{TestResult, abandon, hand, park, reopen, scalar, step};

const EXACT: &str = "SELECT max(at) FROM event WHERE task = 'home-cccc'";

// a task is quiet when more than the days have passed since it moved: not before, not on the exact moment, the
// quietest first, with the whole days it has been quiet, and with the days the caller says.
#[test]
fn a_task_is_quiet_when_more_than_the_days_passed_since_it_moved() -> TestResult {
    let (temp, conn) = quiet_house()?;
    old_task(&conn, "home-aaaa", "Dig the well", "ana", 20)?;
    old_task(&conn, "home-bbbb", "Paint the barn", "ana", 5)?;
    old_task(&conn, "home-cccc", "Tile the roof", "ana", 15)?;
    let now = later(&conn, "0")?;
    let idled = look(&temp, "bo", "home", (14, false, 10), &now)?;
    assert_eq!(ids(&idled), "home-aaaa,home-cccc");
    assert_eq!(idled.total, 2);
    let quiet: Vec<i64> = idled.tasks.iter().map(|task| task.quiet_days).collect();
    assert_eq!(quiet, [20, 15]);
    let shorter = look(&temp, "bo", "home", (1, false, 10), &now)?;
    assert_eq!(ids(&shorter), "home-aaaa,home-cccc,home-bbbb");
    // exactly fourteen days is not more than fourteen days
    let edge = scalar(
        &conn,
        &format!("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ({EXACT}), '+14 days')"),
    )?;
    let on_it = look(&temp, "bo", "home", (14, false, 10), &edge)?;
    assert!(!ids(&on_it).contains("home-cccc"), "{on_it:?}");
    let after = scalar(
        &conn,
        &format!("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ({EXACT}), '+14 days', '+0.002 seconds')"),
    )?;
    let past = look(&temp, "bo", "home", (14, false, 10), &after)?;
    assert!(ids(&past).contains("home-cccc"), "{past:?}");
    // the closed ones are never quiet, and a task is a task of the drawer that was looked at
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "Healthy"))?;
    let later_on = later(&conn, "30")?;
    let all = look(&temp, "bo", "home", (14, false, 10), &later_on)?;
    assert_eq!(ids(&all), "home-cccc,home-bbbb");
    let today = look(&temp, "bo", "home", (14, false, 10), &now)?;
    assert_eq!(ids(&today), "home-cccc");
    Ok(())
}

// the number of days is a whole number from 1 to 3650.
#[test]
fn the_days_are_a_whole_number_from_one_to_3650() -> TestResult {
    let (temp, conn) = quiet_house()?;
    let now = later(&conn, "0")?;
    for days in [0, -3, 3651] {
        let outcome = look(&temp, "bo", "home", (days, false, 10), &now);
        let message = outcome.err().map_or_default(|error| error.to_string());
        assert!(message.contains("--days"), "{days}: {message}");
    }
    look(&temp, "bo", "home", (3650, false, 10), &now)?;
    look(&temp, "bo", "home", (1, false, 10), &now)?;
    Ok(())
}

// anything that happens to a task moves it, and so does a memory saved in it; asking about it, a jot and a memory
// that was saved long ago do not.
#[test]
fn what_happens_to_a_task_moves_it_and_a_question_or_a_jot_does_not() -> TestResult {
    let (temp, conn) = quiet_house()?;
    let all = [
        "home-aaaa",
        "home-bbbb",
        "home-cccc",
        "home-dddd",
        "home-eeee",
        "home-ffff",
        "home-gggg",
        "home-hhhh",
        "home-iiii",
        "home-jjjj",
        "home-kkkk",
    ];
    for id in all {
        old_task(&conn, id, id, "ana", 30)?;
    }
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A word');",
    )?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&step("home-cccc", "bo", "take"))?;
    conn.execute_batch(&park("home-cccc", "bo", "Waiting"))?;
    conn.execute_batch(&abandon("home-dddd", "ana", "Healthy"))?;
    conn.execute_batch(&reopen("home-dddd", "ana", "Sick after all"))?;
    conn.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('home', 'lesson', 'Fresh', 'Written now', 'ana', 'home-eeee')",
    )?;
    conn.execute_batch(
        "INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-ffff', 'ana', 'Clearer', 'Plain', 'Because it is needed')",
    )?;
    conn.execute_batch(&hand("home-hhhh", "ana", "bo", "Bo knows"))?;
    conn.execute_batch("DROP TRIGGER IF EXISTS memory_dated_by_database")?;
    conn.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner, task, created_at) VALUES ('home', 'lesson', 'Old', 'Written long ago', 'ana', 'home-gggg', strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-30 days'))",
    )?;
    conn.execute_batch(
        "INSERT INTO jot (drawer, author, text, task) VALUES ('home', 'wil', 'A jot in the task', 'home-jjjj')",
    )?;
    let now = later(&conn, "0")?;
    let quiet = look(&temp, "bo", "home", (14, true, 20), &now)?;
    assert_eq!(
        sorted(&quiet),
        "home-gggg,home-iiii,home-jjjj,home-kkkk",
        "{quiet:?}"
    );
    // the question was written for the four, and it moved none of them
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "4"
    );
    let ten = later(&conn, "10")?;
    assert_eq!(ids(&look(&temp, "bo", "home", (14, true, 20), &ten)?), "");
    let fifteen = later(&conn, "15")?;
    let again = look(&temp, "bo", "home", (14, false, 20), &fifteen)?;
    assert_eq!(again.total, 11, "{again:?}");
    for task in &again.tasks {
        let asked =
            ["home-gggg", "home-iiii", "home-jjjj", "home-kkkk"].contains(&task.id.as_str());
        let wanted = if asked { (45, Some(15)) } else { (15, None) };
        assert_eq!((task.quiet_days, task.asked_days), wanted, "{task:?}");
    }
    Ok(())
}

// the question is written for each task that is shown and for no other, and not at all when the look is not marked.
#[test]
fn the_question_is_written_only_for_the_tasks_that_are_shown() -> TestResult {
    let (temp, conn) = quiet_house()?;
    for n in 0..12 {
        old_task(
            &conn,
            &format!("home-a{n:03}"),
            &format!("Task {n}"),
            "ana",
            30,
        )?;
    }
    let now = later(&conn, "0")?;
    let unmarked = look(&temp, "bo", "home", (14, false, 5), &now)?;
    assert_eq!((unmarked.total, unmarked.tasks.len()), (12, 5));
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "0"
    );
    let first = look(&temp, "bo", "home", (14, true, 5), &now)?;
    assert_eq!(
        ids(&first),
        "home-a000,home-a001,home-a002,home-a003,home-a004"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM event WHERE action = 'asked' AND agent = 'bo'"
        )?,
        "5"
    );
    let second = look(&temp, "ana", "home", (14, true, 5), &now)?;
    assert_eq!((second.total, second.tasks.len()), (7, 5));
    let third = look(&temp, "bo", "home", (14, true, 5), &now)?;
    assert_eq!(ids(&third), "home-a010,home-a011");
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "12"
    );
    assert_eq!(look(&temp, "bo", "home", (14, true, 5), &now)?.total, 0);
    Ok(())
}

// a question that is newer than the last move keeps the task out until more days than the limit pass; a question
// from before a move does not count; the first time a task comes it has no old question to show.
#[test]
fn a_question_comes_back_only_after_the_days_or_after_a_move() -> TestResult {
    let (temp, conn) = quiet_house()?;
    old_task(&conn, "home-aaaa", "Dig the well", "ana", 40)?;
    old_task(&conn, "home-bbbb", "Paint the barn", "ana", 40)?;
    old_task(&conn, "home-cccc", "Tile the roof", "ana", 40)?;
    old_question(&conn, "home-aaaa", "bo", 10)?;
    old_question(&conn, "home-bbbb", "bo", 20)?;
    old_question(&conn, "home-cccc", "bo", 25)?;
    old_event(&conn, "home-cccc", "ana", "noted", 20)?;
    let now = later(&conn, "0")?;
    let idled = look(&temp, "ana", "home", (14, false, 10), &now)?;
    assert_eq!(ids(&idled), "home-bbbb,home-cccc");
    let waiting: Vec<Option<i64>> = idled.tasks.iter().map(|task| task.asked_days).collect();
    assert_eq!(waiting, [Some(20), None]);
    let days: Vec<i64> = idled.tasks.iter().map(|task| task.quiet_days).collect();
    assert_eq!(days, [40, 20]);
    // the days of the look are the days of the question too
    let short = look(&temp, "ana", "home", (5, false, 10), &now)?;
    assert_eq!(ids(&short), "home-aaaa,home-bbbb,home-cccc");
    assert_eq!(
        short
            .tasks
            .iter()
            .map(|task| task.asked_days)
            .collect::<Vec<_>>(),
        [Some(10), Some(20), None]
    );
    Ok(())
}

// who may look and who may ask: a worker only looks, the personal drawer is looked at by anyone and asked about by
// who may write there, an agent tied to other drawers sees only its own, and a folder is told to say its drawer.
#[test]
fn who_looks_and_who_asks() -> TestResult {
    let (temp, conn) = quiet_house()?;
    old_task(&conn, "home-aaaa", "Dig the well", "ana", 30)?;
    old_task(&conn, "app-aaaa", "Ship the app", "ana", 30)?;
    old_task(&conn, "personal-aaaa", "Private chore", "kai", 30)?;
    let now = later(&conn, "0")?;
    let worker = look(&temp, "wil", "app", (14, true, 10), &now)
        .err()
        .map_or_default(|e| e.to_string());
    assert!(worker.contains("--no-mark"), "{worker}");
    assert_eq!(
        ids(&look(&temp, "wil", "app", (14, false, 10), &now)?),
        "app-aaaa"
    );
    let denied = look(&temp, "bo", "personal", (14, true, 10), &now)
        .err()
        .map_or_default(|e| e.to_string());
    assert!(denied.contains("personal"), "{denied}");
    let denied_read = look(&temp, "bo", "personal", (14, false, 10), &now)
        .err()
        .map_or_default(|e| e.to_string());
    assert!(denied_read.contains("personal"), "{denied_read}");
    assert_eq!(
        ids(&look(&temp, "kai", "personal", (14, false, 10), &now)?),
        "personal-aaaa"
    );
    assert_eq!(
        ids(&look(&temp, "kai", "personal", (14, true, 10), &now)?),
        "personal-aaaa"
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'asked'")?,
        "1"
    );
    let mut store = Store::open(temp.path())?;
    store.add_agent(
        "tia",
        kioku_core::AgentKind::Agent,
        false,
        &["app".to_owned()],
    )?;
    let everywhere =
        |agent: &str, store: &mut Store| -> Result<String, Box<dyn std::error::Error>> {
            let request = IdleTasks {
                scope: Scope::All,
                days: 14,
                mark: false,
                limit: 10,
            };
            Ok(ids(&store.idle_tasks(agent, &request, &now)?))
        };
    let both = everywhere("bo", &mut store)?;
    assert!(
        both == "app-aaaa,home-aaaa" || both == "home-aaaa,app-aaaa",
        "{both}"
    );
    assert_eq!(everywhere("tia", &mut store)?, "app-aaaa");
    let request = IdleTasks {
        scope: Scope::Here(Some(".")),
        days: 14,
        mark: false,
        limit: 10,
    };
    let tied = store
        .idle_tasks("tia", &request, &now)
        .err()
        .map_or_default(|e| e.to_string());
    assert!(tied.contains("--drawer"), "{tied}");
    let request = IdleTasks {
        scope: Scope::Here(None),
        days: 14,
        mark: false,
        limit: 10,
    };
    let nowhere = store
        .idle_tasks("bo", &request, &now)
        .err()
        .map_or_default(|e| e.to_string());
    assert!(nowhere.contains("--drawer"), "{nowhere}");
    let request = IdleTasks {
        scope: Scope::Drawer("home"),
        days: 14,
        mark: false,
        limit: 10,
    };
    assert!(store.idle_tasks("tia", &request, &now).is_err());
    Ok(())
}
