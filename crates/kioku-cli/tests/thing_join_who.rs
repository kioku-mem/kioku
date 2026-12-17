//! `kioku admin thing merge` and `kioku admin thing move`: the line is read before the house is opened and before it is asked who calls,
//! and only the owner goes on; every other agent gets one and the same answer.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::{Out, TestResult};
use joining::at;
use seeing::{Res, Seeing};

const NOT_OWNER: &str = "kioku: only the owner can do this; ask the owner\n";

/// Runs `kioku admin thing <args>` as `agent` in a place that has no house.
fn without_house(house: &Seeing, agent: Option<&str>, args: &[&str]) -> Res<Out> {
    let mut words = vec!["admin", "thing"];
    words.extend_from_slice(args);
    let run = house.sandbox.kioku(&words).no_home();
    let run = match agent {
        Some(name) => run.agent(name),
        None => run,
    };
    run.run()
}

/// The lines that are badly written, with the piece of the cause that the answer has.
fn badly_written() -> Vec<(Vec<&'static str>, &'static str)> {
    let merge_usage = "usage: kioku admin thing merge <name> --into <name>";
    let move_usage = "usage: kioku admin thing move <name> --from <drawer> --to <drawer>";
    let both = "usage: kioku admin thing merge <name> --into <name>\n   or: kioku admin thing move <name> --from <drawer> --to <drawer>";
    vec![
        (vec![], both),
        (vec!["zzz"], both),
        (vec!["merge"], "the option --into is required"),
        (vec!["merge", "Rail"], "the option --into is required"),
        (
            vec!["merge", "Rail", "Front Gate"],
            "the option --into is required",
        ),
        (vec!["merge", "--into", "Front Gate"], merge_usage),
        (
            vec!["merge", "Rail", "--into", "Front Gate", "Extra"],
            merge_usage,
        ),
        (
            vec![
                "merge",
                "Rail",
                "--into",
                "Front Gate",
                "--into",
                "Lamp:site",
            ],
            "the option --into was given twice",
        ),
        (
            vec!["merge", "Rail", "--into", "Front Gate", "--from", "app"],
            "the option --from does not apply to `kioku admin thing merge`",
        ),
        (
            vec!["merge", "Rail", "--into", "Front Gate", "--to", "lab"],
            "the option --to does not apply to `kioku admin thing merge`",
        ),
        (
            vec!["merge", "Rail", "--into"],
            "missing argument for option '--into'",
        ),
        (
            vec!["merge", "Rail", "--into", "Front Gate", "--bogus"],
            "unknown option --bogus",
        ),
        (vec!["move"], "the option --from is required"),
        (
            vec!["move", "Rail", "--from", "app"],
            "the option --to is required",
        ),
        (
            vec!["move", "Rail", "--to", "lab"],
            "the option --from is required",
        ),
        (vec!["move", "--from", "app", "--to", "lab"], move_usage),
        (
            vec!["move", "Rail", "Extra", "--from", "app", "--to", "lab"],
            move_usage,
        ),
        (
            vec![
                "move", "Rail", "--from", "app", "--from", "yard", "--to", "lab",
            ],
            "the option --from was given twice",
        ),
        (
            vec![
                "move", "Rail", "--from", "app", "--to", "lab", "--to", "yard",
            ],
            "the option --to was given twice",
        ),
        (
            vec![
                "move",
                "Rail",
                "--from",
                "app",
                "--to",
                "lab",
                "--into",
                "Front Gate",
            ],
            "the option --into does not apply to `kioku admin thing move`",
        ),
        (
            vec!["move", "Rail", "--from", "app", "--to"],
            "missing argument for option '--to'",
        ),
    ]
}

// everything badly written is code 2 with the cause that the reader of the options of the program gives, and it is said without a house
// and by whoever calls: the base is not opened and nobody is asked who calls, so nothing of the house leaks.
#[test]
fn a_badly_written_line_is_code_2_before_the_house_is_opened_and_before_the_owner_is_asked()
-> TestResult {
    let house = Seeing::new()?;
    for (args, piece) in badly_written() {
        for agent in [None, Some("pat"), Some("bo"), Some("wil"), Some("ghost")] {
            let out = without_house(&house, agent, &args)?;
            assert_eq!(out.code, 2, "{agent:?} {args:?}: {out:?}");
            assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
            assert!(out.stderr.starts_with("kioku: "), "{args:?}: {out:?}");
            assert!(
                out.stderr.contains(piece),
                "{agent:?} {args:?} lacks {piece}: {out:?}"
            );
        }
        let out = house.refused_as(Some("bo"), &args, 2)?;
        assert!(out.stderr.contains(piece), "{args:?}: {out:?}");
    }
    Ok(())
}

// what is well written is not read as badly written: the value may be glued to the option, `--` ends the options, and a line that is
// good goes on to open the house (without one, it is the answer of a missing house and not a usage error).
#[test]
fn a_good_line_goes_on_and_the_value_may_be_glued_to_the_option() -> TestResult {
    let house = Seeing::new()?;
    for args in [
        vec!["merge", "Rail", "--into=Front Gate"],
        vec!["merge", "--into", "Front Gate", "--", "Rail"],
        vec!["move", "Rail", "--from=app", "--to=lab"],
    ] {
        let out = without_house(&house, None, &args)?;
        assert_ne!(out.code, 2, "{args:?}: {out:?}");
        assert!(!out.stderr.contains("usage"), "{args:?}: {out:?}");
    }
    let out = house.refused(&["merge", "--into", "Front Gate", "--", "Rail"], 1)?;
    assert!(out.stderr.contains("no thing 'Rail'"), "{out:?}");
    let out = house.refused(&["merge", "Rail", "--into=Front Gate"], 1)?;
    assert!(out.stderr.contains("no thing 'Rail'"), "{out:?}");
    let out = house.refused(&["move", "Rail", "--from=app", "--to=lab"], 1)?;
    assert!(
        out.stderr.contains("no thing 'Rail' in drawer app"),
        "{out:?}"
    );
    Ok(())
}

// every agent that is not the owner gets the same answer, to the letter, whatever they wrote after: a thing that is there, one that is
// not, a drawer that is not, what is personal, and a line of the other command; and nothing is written.
#[test]
fn an_agent_that_is_not_the_owner_gets_the_same_answer_whatever_it_wrote() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;
    house.thing("personal", "Budget", "budget", "data", "ana")?;
    let lines: Vec<Vec<String>> = vec![
        vec![
            "merge".into(),
            "Rail".into(),
            "--into".into(),
            "Front Gate".into(),
        ],
        vec![
            "merge".into(),
            "No Such".into(),
            "--into".into(),
            "Front Gate".into(),
        ],
        vec![
            "merge".into(),
            at("Rail", "nowhere"),
            "--into".into(),
            "Front Gate".into(),
        ],
        vec![
            "merge".into(),
            at("Budget", "personal"),
            "--into".into(),
            "Front Gate".into(),
        ],
        vec![
            "merge".into(),
            "Rail".into(),
            "--into".into(),
            "Rail".into(),
        ],
        vec![
            "move".into(),
            "Rail".into(),
            "--from".into(),
            "app".into(),
            "--to".into(),
            "lab".into(),
        ],
        vec![
            "move".into(),
            "Ghost".into(),
            "--from".into(),
            "nowhere".into(),
            "--to".into(),
            "lab".into(),
        ],
        vec![
            "move".into(),
            "Budget".into(),
            "--from".into(),
            "personal".into(),
            "--to".into(),
            "lab".into(),
        ],
    ];
    for agent in ["bo", "ana", "wil", "tia"] {
        for line in &lines {
            let args: Vec<&str> = line.iter().map(String::as_str).collect();
            let out = house.refused_as(Some(agent), &args, 1)?;
            assert_eq!(out.stderr, NOT_OWNER, "{agent}: {args:?}");
        }
    }
    Ok(())
}

// the owner is who calls with no agent and who calls as the owner by its name; an agent that the house does not know is told so, as
// for every command.
#[test]
fn the_owner_goes_on_with_no_agent_or_with_its_name_and_an_unknown_agent_is_told_so() -> TestResult
{
    let house = Seeing::new()?;
    house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;
    house.thing("app", "Hinge", "hinge", "machine", "bo")?;
    let out = house.admin_thing(None, &["merge", "Rail", "--into", "Front Gate"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let out = house.admin_thing(Some("pat"), &["merge", "Hinge", "--into", "Front Gate"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .starts_with("merged Hinge | machine | drawer app | into Front Gate"),
        "{out:?}"
    );
    house.thing("app", "Lock", "lock", "machine", "bo")?;
    let out = house.admin_thing(
        Some("pat"),
        &["move", "Lock", "--from", "app", "--to", "lab"],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    let out = house.refused_as(Some("ghost"), &["merge", "Lock", "--into", "Front Gate"], 1)?;
    assert!(
        out.stderr
            .starts_with("kioku: agent 'ghost' is not registered; ask the owner to add it"),
        "{out:?}"
    );
    Ok(())
}

// the usage line of `admin`, the one that comes out with a word that does not exist, names the two commands.
#[test]
fn the_usage_line_of_admin_names_the_two_commands() -> TestResult {
    let house = Seeing::new()?;
    let out = house.sandbox.kioku(&["admin", "zzz"]).run()?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stderr.contains("thing merge|move"), "{out:?}");
    Ok(())
}
