//! What a tied agent meets where the pieces cross: the notes of a session and the move between drawers give a task
//! that it does not see the answer of a task that does not exist; the setting of the language is the owner's and
//! never lists drawers; a save that the door stops stays a stop and none of the refusals of this piece touches it;
//! and the agreement of a session is saved and replaced with the rules of the dates in place.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use sessions::{rung, said_in};
use std::path::{Path, PathBuf};
use tasks::{count, said};

const SESSION: &str = "abcdefghijkl";

struct World {
    sandbox: Sandbox,
    app: PathBuf,
    own: String,
    other: String,
    hidden: String,
}

fn opened_by(
    sandbox: &Sandbox,
    agent: &str,
    folder: &Path,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = sandbox
        .kioku(&["open", "--why", "To see it", "--", title])
        .agent(agent)
        .dir(folder)
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(tasks::opened_id(&out))
}

/// A house with the drawers `app` and `shop`, the owner `pat`, `bo` who is not tied and `tia` tied to `app`. `tia`
/// has two tasks in `app` and `bo` one in `shop`, which `tia` does not see.
fn world() -> Result<World, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let app = sandbox.add_drawer("app", "projects/app")?;
    let shop = sandbox.add_drawer("shop", "projects/shop")?;
    said(
        &sandbox,
        "pat",
        0,
        &["admin", "agent", "add", "tia", "--drawer", "app"],
    )?;
    let own = opened_by(&sandbox, "tia", &app, "Mend the gate")?;
    let other = opened_by(&sandbox, "tia", &app, "Paint the fence")?;
    let hidden = opened_by(&sandbox, "bo", &shop, "Count the stock")?;
    Ok(World {
        sandbox,
        app,
        own,
        other,
        hidden,
    })
}

fn said_by_tia(w: &World, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    w.sandbox
        .kioku(args)
        .agent("tia")
        .session(SESSION)
        .dir(&w.app)
        .run()
}

fn wording(out: &Out, id: &str) -> String {
    format!(
        "{} {} {}",
        out.code,
        out.stdout.replace(id, "<id>"),
        out.stderr.replace(id, "<id>")
    )
}

fn history(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    count(
        sandbox,
        "SELECT (SELECT count(*) FROM event) + (SELECT count(*) FROM task_move) + (SELECT count(*) FROM task_step)",
    )
}

// a task of another drawer that a tied agent names in the commands of the sessions and of the moves gets the answer of
// a task that is not there, word for word but for the id it typed; nothing is written and the rung stays where it was.
#[test]
fn a_task_of_another_drawer_is_answered_as_a_task_that_does_not_exist() -> TestResult {
    let w = world()?;
    said_by_tia(&w, &["take", &w.own])?
        .code
        .eq(&0)
        .then_some(())
        .ok_or("take")?;
    assert_eq!(rung(&w.sandbox, SESSION)?, w.own);
    let missing = "shop-zzzz";
    let templates: [&[&str]; 8] = [
        &["take", "{t}"],
        &["take", "{t}", "--relay"],
        &["move", "{o}", "--to", "{t}", "--reason", "Closer"],
        &["move", "{t}", "--to", "{o}", "--reason", "Closer"],
        &["edit", "{t}", "--title", "Renamed", "--reason", "Clearer"],
        &["note", "{t}", "A word"],
        &["close", "{t}", "--abandoned", "--reason", "Gone"],
        &["show", "{t}"],
    ];
    for template in templates {
        let run = |id: &str| -> Result<Out, Box<dyn std::error::Error>> {
            let args: Vec<String> = template
                .iter()
                .map(|word| word.replace("{t}", id).replace("{o}", &w.other))
                .collect();
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            said_by_tia(&w, &refs)
        };
        let before = history(&w.sandbox)?;
        let seen = run(&w.hidden)?;
        let none = run(missing)?;
        assert_eq!(seen.code, 1, "{template:?}: {seen:?}");
        let (a, b) = (wording(&seen, &w.hidden), wording(&none, missing));
        assert_eq!(a, b, "{template:?}");
        for word in ["shop", "tied", "Count the stock"] {
            assert!(!a.contains(word), "{template:?} leaks {word}: {a}");
        }
        assert_eq!(history(&w.sandbox)?, before, "{template:?} wrote something");
        assert_eq!(
            rung(&w.sandbox, SESSION)?,
            w.own,
            "{template:?} moved the rung"
        );
    }
    Ok(())
}

// the setting of the language is the owner's: a tied agent is refused without any list of drawers, and the owner
// and the other agents are refused the same way they were.
#[test]
fn the_language_setting_never_lists_drawers() -> TestResult {
    let w = world()?;
    for agent in ["tia", "bo"] {
        for args in [
            &["admin", "language", "spanish"][..],
            &["admin", "language"][..],
        ] {
            let out = w.sandbox.kioku(args).agent(agent).dir(&w.app).run()?;
            assert_ne!(out.code, 0, "{agent} {args:?}: {out:?}");
            let text = out.all();
            for word in ["the drawers you see", "shop", "tied"] {
                assert!(!text.contains(word), "{agent} {args:?} says {word}: {text}");
            }
        }
    }
    let kept: String = tasks::text(&w.sandbox, "SELECT value FROM meta WHERE key = 'language'")?;
    assert_eq!(kept, "none");
    Ok(())
}

// the agreement of a session is a memory that is saved and then replaced, and the rules that refuse a date written by
// hand are in the house while it happens; the dates it carries are the ones of the database.
#[test]
fn an_agreement_is_saved_and_replaced_with_the_rules_of_the_dates_in_place() -> TestResult {
    let w = world()?;
    let rules: i64 = count(
        &w.sandbox,
        "SELECT count(*) FROM sqlite_schema WHERE type = 'trigger' \
         AND name IN ('event_dated_by_database', 'memory_dated_by_database')",
    )?;
    assert_eq!(rules, 2);
    said_by_tia(&w, &["take", &w.own])?;
    for text in ["Small commits", "Small commits, each one run"] {
        let out = said_by_tia(&w, &["session", "agree", "commits", text])?;
        assert_eq!(out.code, 0, "{out:?}");
    }
    let held: String = tasks::text(
        &w.sandbox,
        &format!(
            "SELECT group_concat(state || ':' || body, '|') FROM (SELECT * FROM memory WHERE task = '{}' ORDER BY id)",
            w.own
        ),
    )?;
    assert_eq!(
        held,
        "superseded:Small commits|current:Small commits, each one run"
    );
    let stale = count(
        &w.sandbox,
        "SELECT count(*) FROM memory WHERE created_at < strftime('%Y', 'now')",
    )?;
    assert_eq!(stale, 0);
    Ok(())
}

// a save that the door stops is a stop (code 4, the answer on the normal output, nothing on the error output); the
// refusals of this piece are codes 1 and 2 and the hint of the hash is a usage failure, so none of them touches it.
#[test]
fn a_stop_stays_a_stop_and_the_refusals_stay_refusals() -> TestResult {
    let w = world()?;
    let title = "The gate hangs on two new hinges";
    let first = w
        .sandbox
        .kioku(&[
            "save",
            "--task",
            &w.own,
            "--kind",
            "lesson",
            "--",
            title,
            "Hinges come in pairs",
        ])
        .agent("tia")
        .dir(&w.app)
        .run()?;
    assert_eq!(first.code, 0, "{first:?}");
    let stop = w
        .sandbox
        .kioku(&[
            "save",
            "--task",
            &w.own,
            "--kind",
            "lesson",
            "--",
            title,
            "Hinges come in pairs",
        ])
        .agent("tia")
        .dir(&w.app)
        .run()?;
    assert_eq!(stop.code, 4, "{stop:?}");
    assert!(stop.stderr.is_empty(), "{stop:?}");
    for word in ["the drawers you see", "comment", "unknown drawer"] {
        assert!(!stop.stdout.contains(word), "{word}: {stop:?}");
    }
    // naming a drawer that is not on its list is refused first, with the answer of a drawer that is not there
    let outside = w
        .sandbox
        .kioku(&[
            "save",
            "--drawer",
            "shop",
            "--kind",
            "lesson",
            "--",
            title,
            "Hinges come in pairs",
        ])
        .agent("tia")
        .dir(&w.app)
        .run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    assert!(
        outside.stderr.contains("unknown drawer 'shop'"),
        "{outside:?}"
    );
    // a number that the terminal ate is a usage failure
    let eaten = w.sandbox.kioku(&["show"]).agent("tia").dir(&w.app).run()?;
    assert_eq!(eaten.code, 2, "{eaten:?}");
    assert!(eaten.stderr.contains("comment"), "{eaten:?}");
    assert!(eaten.stdout.is_empty(), "{eaten:?}");
    Ok(())
}

// the owner and the agents that are not tied still say what they said, with the list of the drawers there are
#[test]
fn an_agent_that_is_not_tied_still_gets_every_drawer_listed() -> TestResult {
    let w = world()?;
    let out = said_in(
        &w.sandbox,
        "bo",
        SESSION,
        1,
        &[
            "save", "--drawer", "nowhere", "--kind", "lesson", "--", "A", "b",
        ],
    )?;
    assert!(out.stderr.contains("unknown drawer 'nowhere'"), "{out:?}");
    assert!(out.stderr.contains("the drawers you see"), "{out:?}");
    assert!(out.stderr.contains("shop"), "{out:?}");
    Ok(())
}
