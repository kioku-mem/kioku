//! `kioku wire` and who declares: only a registered agent that is not a worker, only about a memory it sees, that is current and
//! that it may write about; a memory that is not there, one in the internal drawer and one that the caller does not see get the
//! same answer, and everything that is refused leaves nothing written.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at, has_line};

// no agent in the environment is a badly written order, and an agent that is not registered is refused with the way out.
#[test]
fn an_agent_is_needed_and_it_has_to_be_registered() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let number = memory.to_string();
    let none = map
        .sandbox
        .kioku(&["wire", &number, "--thing", "Pottery Kiln:machine"])
        .run()?;
    assert_eq!(none.code, 2, "{none:?}");
    assert!(none.stderr.contains("KIOKU_AGENT"), "{none:?}");
    let unknown = map.refused("zed", memory, &["--thing", "Pottery Kiln:machine"], 1)?;
    assert!(
        unknown
            .stderr
            .contains("agent 'zed' is not registered; ask the owner to add it"),
        "{unknown:?}"
    );
    Ok(())
}

// a worker does not declare and is told where to leave its note.
#[test]
fn a_worker_does_not_declare() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let out = map.refused("wil", memory, &["--thing", "Pottery Kiln:machine"], 1)?;
    assert!(
        out.stderr.contains("a worker does not wire memories") && out.stderr.contains("kioku jot"),
        "{out:?}"
    );
    Ok(())
}

// the owner and any agent that writes may declare about a memory that another agent saved.
#[test]
fn the_owner_and_other_agents_declare_about_the_memory_of_another() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let by_owner = map.wired("pat", memory, &["--thing", "Pottery Kiln:machine"])?;
    assert!(by_owner.stdout.contains("| new |"), "{by_owner:?}");
    let by_tia = map.wired("tia", memory, &["--thing", "Wheel:machine"])?;
    assert!(by_tia.stdout.contains("| new |"), "{by_tia:?}");
    let kiln = map.thing("app", "pottery kiln", "machine")?;
    assert_eq!(map.mention(memory, &kiln)?, "pat|0|-");
    assert_eq!(
        map.text("SELECT agent FROM thing WHERE plain = 'wheel'")?,
        "tia"
    );
    Ok(())
}

// a memory that does not exist, one in the internal drawer and one that a tied agent does not see get the same answer byte for
// byte, once the number is taken out.
#[test]
fn a_memory_that_is_not_seen_is_answered_as_one_that_is_not_there() -> TestResult {
    let map = Map::new()?;
    let hidden = map.save("bo", "yard", "Shed notes")?;
    map.hand(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('system', 'lesson', 'Inner note', 'An inner body', 'pat')",
    )?;
    let inner: i64 = map
        .text("SELECT max(id) FROM memory WHERE drawer = 'system'")?
        .parse()?;
    let args = ["--thing", "Pottery Kiln:machine"];
    let nothing = map.refused("tia", 99999, &args, 1)?;
    let by_tied = map.refused("tia", hidden, &args, 1)?;
    let by_system = map.refused("bo", inner, &args, 1)?;
    assert!(
        nothing.stderr.contains("there is no memory #99999"),
        "{nothing:?}"
    );
    let plain = |text: &str, number: i64| text.replace(&number.to_string(), "N");
    assert_eq!(
        plain(&nothing.stderr, 99999),
        plain(&by_tied.stderr, hidden)
    );
    assert_eq!(
        plain(&nothing.stderr, 99999),
        plain(&by_system.stderr, inner)
    );
    assert!(!by_system.all().contains("Inner"), "{by_system:?}");
    Ok(())
}

// a memory that was replaced says which one counts today, following the chain; one that is archived says so.
#[test]
fn a_memory_that_is_not_current_says_what_it_is() -> TestResult {
    let map = Map::new()?;
    let first = map.save("bo", "app", "Kiln schedule")?;
    for reason in ["First fix", "Second fix"] {
        let done = map
            .sandbox
            .kioku(&[
                "supersede",
                &map.text("SELECT max(id) FROM memory")?,
                "--reason",
                reason,
                "--",
                "Kiln again",
                "A new body",
            ])
            .agent("bo")
            .run()?;
        assert_eq!(done.code, 0, "{done:?}");
    }
    let today = map.text("SELECT max(id) FROM memory")?;
    let out = map.refused("bo", first, &["--thing", "Pottery Kiln:machine"], 1)?;
    assert!(
        out.stderr
            .contains(&format!("memory #{first} is superseded"))
            && out
                .stderr
                .contains(&format!("the one that counts today is #{today}")),
        "{out:?}"
    );
    let old = map.save("bo", "app", "Shed notes")?;
    map.hand(&format!(
        "DROP TRIGGER memory_keep; UPDATE memory SET state = 'archived' WHERE id = {old}"
    ))?;
    let archived = map.refused("bo", old, &["--thing", "Pottery Kiln:machine"], 1)?;
    assert!(
        archived
            .stderr
            .contains(&format!("memory #{old} is archived")),
        "{archived:?}"
    );
    Ok(())
}

// the personal drawer: an agent that was allowed there declares and the thing is made there; one that was not allowed does not
// declare about a personal memory.
#[test]
fn a_personal_memory_is_declared_only_by_who_may_write_there() -> TestResult {
    let map = Map::new()?;
    let saved = map
        .sandbox
        .kioku(&[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "--",
            "Diary",
            "A private body",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let memory = wiring::number_of(&saved)?;
    let refused = map.refused("bo", memory, &["--thing", "Secret Plan:data"], 1)?;
    assert!(!refused.all().contains("Diary"), "{refused:?}");
    let done = map.wired("ana", memory, &["--thing", "Secret Plan:data"])?;
    assert!(done.stdout.contains("| new | data"), "{done:?}");
    assert_eq!(
        map.text("SELECT drawer FROM thing WHERE plain = 'secret plan'")?,
        "personal"
    );
    Ok(())
}

// an agent tied to a drawer declares about the memories of that drawer and no others.
#[test]
fn a_tied_agent_declares_only_in_its_drawer() -> TestResult {
    let map = Map::new()?;
    let mine = map.save("bo", "app", "Kiln schedule")?;
    let theirs = map.save("bo", "yard", "Shed notes")?;
    map.wired("tia", mine, &["--thing", "Pottery Kiln:machine"])?;
    map.refused("tia", theirs, &["--thing", "Pottery Kiln:machine"], 1)?;
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "1");
    Ok(())
}

// the rule of the personal drawer is for an alias only: who writes in a personal memory names with `--thing` what lives in the
// house, with a drawer said with an at sign, and says the kind when there are several, as from any other memory, and the memory
// is left talking about each thing.
#[test]
fn a_personal_memory_names_things_of_outside_with_no_personal_rule() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("ana", "personal", "Diary")?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing(&home, "Boiler", "machine", "ana")?;
    map.hand_thing("yard", "Router", "machine", "bo")?;
    map.hand_thing(&home, "Press", "machine", "ana")?;
    map.hand_thing(&home, "Press", "program", "ana")?;
    let house = map.wired("ana", memory, &["--thing", "Boiler"])?;
    assert!(
        has_line(&house, "  thing Boiler", &["| used", "machine", &home]),
        "{house:?}"
    );
    let boiler = map.thing(&home, "boiler", "machine")?;
    assert_eq!(map.mention(memory, &boiler)?, "ana|0|-");
    let named = map.wired("ana", memory, &["--thing", &at("Router", "yard")])?;
    assert!(
        has_line(&named, "  thing Router", &["| used", "machine", "yard"]),
        "{named:?}"
    );
    let router = map.thing("yard", "router", "machine")?;
    assert_eq!(map.mention(memory, &router)?, "ana|0|-");
    let several = map.refused("ana", memory, &["--thing", "Press"], 1)?;
    assert!(several.stderr.contains("needs a kind"), "{several:?}");
    assert!(!several.stderr.contains("personal"), "{several:?}");
    Ok(())
}
