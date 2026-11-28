//! What the ladder shares with the general rules: an agent tied to some drawers is answered, for a task of another drawer,
//! exactly as for a task that does not exist and exactly as `kioku show` answers; and no refusal of the ladder stops at
//! a bare no: each one names the command, the variable or the way that does work.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ladder::{ask, open_plain};
use sessions::{folder, go, said_in};
use tasks::{ready, snapshot};

/// What one refusal case holds: the arguments, the agent, the session, the exit code and the ways it names.
type Refusal<'a> = (Vec<&'a str>, Option<&'a str>, &'a str, i32, &'a [&'a str]);

// a tied agent that asks for the ladder of a task of a drawer it does not see gets what `kioku show` gives it and what
// it would get for an id that does not exist, word for word except the id; nothing says that the task or the drawer is
// there, and nothing is written.
#[test]
fn a_tied_agent_is_answered_as_for_a_task_that_does_not_exist() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let hidden = open_plain(&sandbox, None, "Mend the gate")?;
    let before = snapshot(&sandbox)?;
    let ghost = "home-zzzz";
    let seen = ask(&sandbox, "tia", None, Some(&hidden))?;
    let unseen = ask(&sandbox, "tia", None, Some(ghost))?;
    let shown = sandbox.kioku(&["show", &hidden]).agent("tia").run()?;
    assert_eq!(seen.code, 1, "{seen:?}");
    assert_eq!(seen.stdout, unseen.stdout);
    assert_eq!(
        seen.stderr.replace(&hidden, "<id>"),
        unseen.stderr.replace(ghost, "<id>")
    );
    assert_eq!(seen.stderr, shown.stderr, "{seen:?} {shown:?}");
    assert!(
        seen.stderr
            .contains(&format!("there is no task '{hidden}'"))
    );
    for word in ["tied", "drawer", "home", "Mend the gate"] {
        assert!(
            !seen.stderr.replace(&hidden, "").contains(word),
            "{word}: {seen:?}"
        );
    }
    assert_eq!(before, snapshot(&sandbox)?);
    Ok(())
}

// every refusal of the ladder says what to do: the task that is not there points to the lists, a number is told apart from
// a task, a command line that is wrong gives the usage, a missing agent or house names its variable, an agent that is not
// registered says whom to ask, and a damaged file of notes names the way out.
#[test]
fn every_refusal_of_the_ladder_names_the_way_that_works() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &gate])?;
    std::fs::write(folder(&sandbox).join("s5.json"), b"{half")?;
    let cases: Vec<Refusal> = vec![
        (
            vec!["ladder", "home-zzzz"],
            Some("ana"),
            "s1",
            1,
            &["kioku list", "kioku search"],
        ),
        (vec!["ladder", "12"], Some("ana"), "s1", 1, &["kioku list"]),
        (
            vec!["ladder", gate.as_str(), "home-zzzz"],
            Some("ana"),
            "s1",
            2,
            &["usage: kioku ladder [<task>]"],
        ),
        (
            vec!["ladder", gate.as_str()],
            None,
            "s1",
            2,
            &["KIOKU_AGENT"],
        ),
        (vec!["ladder"], Some("ghost"), "s1", 1, &["ask the owner"]),
        (
            vec!["ladder"],
            Some("ana"),
            "s5",
            1,
            &["kioku ladder <task>", "kioku session show"],
        ),
    ];
    for (args, agent, session, code, ways) in cases {
        let mut run = sandbox.kioku(&args).session(session);
        if let Some(agent) = agent {
            run = run.agent(agent);
        }
        let out = run.run()?;
        assert_eq!(out.code, code, "{args:?}: {out:?}");
        for way in ways {
            assert!(out.all().contains(way), "{args:?} lacks {way}: {out:?}");
        }
    }
    let nowhere = sandbox.root().join("nowhere");
    let out = sandbox
        .kioku(&["ladder"])
        .agent("ana")
        .home_var(&nowhere.to_string_lossy())
        .run()?;
    assert_eq!(out.code, 3, "{out:?}");
    assert!(out.all().contains("KIOKU_HOME"), "{out:?}");
    Ok(())
}

// a number that a terminal ate (`kioku ladder #5` reaches the program as `kioku ladder`) is a valid command for the
// ladder, which takes a task and not a number: with no rung it says how to name the task, and a task of the form
// of an id never starts with a hash.
#[test]
fn a_lost_argument_leaves_the_way_to_name_the_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = go(&sandbox, Some("ana"), Some("s7"), &["ladder"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("kioku ladder <task>"), "{out:?}");
    Ok(())
}
