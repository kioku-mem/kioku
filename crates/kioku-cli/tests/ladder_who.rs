//! Who may ask for the ladder and what is refused: no agent, no house, a database that does not answer, a task that does
//! not exist or that the agent does not see, and a command line that is not understood.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ladder::{ask, decide, lines_with, open_plain, show};
use sessions::{folder, names, said_in};
use tasks::{ready, snapshot};

// without an agent the command says where to give it, and exits with 2, with or without a task, and writes nothing.
#[test]
fn without_an_agent_it_says_where_to_give_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &gate])?;
    let before = (snapshot(&sandbox)?, names(&folder(&sandbox)));
    for args in [&["ladder", gate.as_str()][..], &["ladder"][..]] {
        let out = sandbox.kioku(args).session("s1").run()?;
        assert_eq!(out.code, 2, "{out:?}");
        assert!(out.all().contains("KIOKU_AGENT"), "{out:?}");
    }
    assert_eq!(before, (snapshot(&sandbox)?, names(&folder(&sandbox))));
    Ok(())
}

// without a house it says where to give it (3) and creates nothing; a database that is not one answers 3 too.
#[test]
fn without_a_house_or_with_a_dead_database_it_exits_with_3() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    let missing = sandbox.root().join("nowhere");
    let out = sandbox
        .kioku(&["ladder", &gate])
        .agent("ana")
        .home_var(&missing.to_string_lossy())
        .run()?;
    assert_eq!(out.code, 3, "{out:?}");
    assert!(out.all().contains("KIOKU_HOME"), "{out:?}");
    assert!(!missing.exists());
    let loose = sandbox
        .kioku(&["ladder", &gate])
        .agent("ana")
        .no_home()
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(loose.code, 3, "{loose:?}");
    std::fs::write(sandbox.database(), b"this is not a database")?;
    for args in [&["ladder", gate.as_str()][..], &["ladder"][..]] {
        let down = sandbox.kioku(args).agent("ana").session("s1").run()?;
        assert_eq!(down.code, 3, "{down:?}");
    }
    Ok(())
}

// what does not exist, is not a task or is badly written is refused with the id and no title, and nothing is written.
#[test]
fn what_is_not_a_task_or_not_there_is_refused_and_nothing_is_written() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    let shed = open_plain(&sandbox, None, "Paint the shed")?;
    let before = (snapshot(&sandbox)?, names(&folder(&sandbox)));
    for (args, code, named) in [
        (vec!["ladder", "home-zzzz"], 1, "home-zzzz"),
        (vec!["ladder", "12"], 1, "12"),
        (vec!["ladder", gate.as_str(), shed.as_str()], 2, "ladder"),
        (vec!["ladder", "--nope"], 2, "--nope"),
        (vec!["ladder", gate.as_str(), "--all"], 2, "--all"),
    ] {
        let out = sandbox.kioku(&args).agent("ana").session("s1").run()?;
        assert_eq!(out.code, code, "{args:?}: {out:?}");
        assert!(out.all().contains(named), "{args:?}: {out:?}");
        assert!(!out.all().contains("Mend the gate"), "{out:?}");
        assert!(!out.all().contains('#'), "{out:?}");
    }
    assert_eq!(before, (snapshot(&sandbox)?, names(&folder(&sandbox))));
    Ok(())
}

// an agent tied to one drawer sees the tasks of that drawer and knows nothing of the others: neither their title nor
// what they hold; that holds for a task that is given and for the rung of the session.
#[test]
fn a_tied_agent_does_not_see_the_tasks_of_other_drawers() -> TestResult {
    let (sandbox, app) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    let hinge = open_plain(&sandbox, Some(&gate), "Oil the hinge")?;
    decide(&sandbox, &gate, "Gate choice alphaa", "Taken for the gate")?;
    let made = sandbox
        .kioku(&["open", "--why", "Because it is needed", "--", "App work"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let mine = tasks::opened_id(&made);
    let own = ask(&sandbox, "tia", None, Some(&mine))?;
    assert_eq!(own.code, 0, "{own:?}");
    assert_eq!(
        lines_with(&own, &format!("ladder {mine} | work {mine} | given")),
        1
    );
    said_in(&sandbox, "ana", "sT", 0, &["note", &gate, "a step"])?;
    let before = (snapshot(&sandbox)?, names(&folder(&sandbox)));
    for (session, task) in [
        (None, Some(gate.as_str())),
        (Some("sT"), None),
        (None, Some(hinge.as_str())),
    ] {
        let out = ask(&sandbox, "tia", session, task)?;
        assert_eq!(out.code, 1, "{out:?}");
        let text = out.all();
        assert!(text.contains(&gate) || text.contains(&hinge), "{text}");
        for hidden in [
            "Mend the gate",
            "Oil the hinge",
            "Gate choice",
            "Taken for the gate",
        ] {
            assert!(!text.contains(hidden), "{text}");
        }
    }
    assert_eq!(before, (snapshot(&sandbox)?, names(&folder(&sandbox))));
    // the owner of the house sees all of it
    let all = show(&sandbox, None, Some(&gate))?;
    assert_eq!(lines_with(&all, "Gate choice alphaa"), 1);
    Ok(())
}

// an agent that is not registered is refused with its name, also when the session has no rung and there is nothing else to
// say; nothing is written.
#[test]
fn an_unregistered_agent_is_refused_even_without_a_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    let before = (snapshot(&sandbox)?, names(&folder(&sandbox)));
    for task in [None, Some(gate.as_str())] {
        let out = ask(&sandbox, "ghost", Some("s1"), task)?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.all().contains("ghost"), "{out:?}");
        assert_eq!(lines_with(&out, "no rung"), 0);
    }
    assert_eq!(before, (snapshot(&sandbox)?, names(&folder(&sandbox))));
    Ok(())
}
