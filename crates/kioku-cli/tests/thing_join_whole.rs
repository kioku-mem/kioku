//! `kioku admin thing merge` and `kioku admin thing move` write all or nothing, leave no event, do not change what the other commands of
//! the map read, and leave `kioku admin relocate` of tasks alone.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use joining::at;
use seeing::{Res, Seeing};

/// A house with two things to merge that have a cable of each way, a mention and an alias to pass.
fn pair() -> Res<Seeing> {
    let house = Seeing::new()?;
    let (ma, mb, mc) = (
        house.save("bo", "app", "Gate note")?,
        house.save("bo", "app", "Sister note")?,
        house.save("bo", "app", "Rail note")?,
    );
    let sister = house.thing("app", "Gate Sister", "gate sister", "machine", "bo")?;
    house.thing("app", "Gate Twin", "gate twin", "machine", "bo")?;
    let rail = house.thing("app", "Rail", "rail", "machine", "bo")?;
    house.paper_cable((&sister, "uses", &rail, "done"), "plan.md")?;
    house.memory_cable((&rail, "works_with", &sister, "done"), mc, "bo")?;
    house.mention_row(ma, &sister, "bo", 0)?;
    house.alias(&sister, "Sister Gate", "sister gate", Some(mb))?;
    Ok(house)
}

// a step of the middle that the database refuses leaves nothing written, not even what the steps before did, and the answer says that
// nothing was merged and what the database said; the same line with no fault is done.
#[test]
fn a_merge_is_all_or_nothing_whichever_step_the_database_refuses() -> TestResult {
    let house = pair()?;
    for (name, fault) in [
        (
            "boom_cable",
            "BEFORE UPDATE OF from_thing, to_thing ON cable",
        ),
        ("boom_alias", "BEFORE UPDATE OF thing ON thing_alias"),
        ("boom_mark", "BEFORE UPDATE OF merged_into ON thing"),
        ("boom_alias_ins", "BEFORE INSERT ON thing_alias"),
        ("boom_mention", "BEFORE UPDATE OF thing ON mention"),
    ] {
        house.sql(&format!(
            "CREATE TRIGGER {name} {fault} BEGIN SELECT RAISE(ABORT, 'boom'); END"
        ))?;
        let out = house.refused(&["merge", "Gate Sister", "--into", "Gate Twin"], 1)?;
        assert_eq!(
            out.stderr, "kioku: nothing was merged: the database refused it: boom\n",
            "{name}"
        );
        house.sql(&format!("DROP TRIGGER {name}"))?;
    }
    let out = house.done(&["merge", "Gate Sister", "--into=Gate Twin"])?;
    assert_eq!(
        out.stdout,
        "merged Gate Sister | machine | drawer app | into Gate Twin | machine | drawer app | cables 2 | retired 0 | mentions 1 | aliases 2\n"
    );
    Ok(())
}

// the same for a move: the row that the database refuses leaves no row in the table of moves.
#[test]
fn a_move_is_all_or_nothing() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Frame note")?;
    let frame = house.thing("app", "Frame", "frame", "data", "bo")?;
    let rail = house.thing("app", "Rail", "rail", "machine", "bo")?;
    house.paper_cable((&frame, "uses", &rail, "done"), "plan.md")?;
    house.mention_row(memory, &frame, "bo", 0)?;
    house.alias(&frame, "Chassis", "chassis", None)?;
    house.sql("CREATE TRIGGER boom_drawer BEFORE UPDATE OF drawer ON thing BEGIN SELECT RAISE(ABORT, 'boom'); END")?;

    let out = house.refused(&["move", "Frame", "--from", "app", "--to", "lab"], 1)?;
    assert_eq!(
        out.stderr,
        "kioku: nothing was moved: the database refused it: boom\n"
    );
    assert_eq!(house.cell("SELECT count(*) FROM thing_move")?, "0");
    house.sql("DROP TRIGGER boom_drawer")?;

    let out = house.done(&["move", "Frame", "--from", "app", "--to", "lab"])?;
    assert_eq!(
        out.stdout,
        "moved Frame | data | from app to lab | aliases 1 | cables 1 | mentions 1\n"
    );
    Ok(())
}

// neither command writes an event, a memory or a task: the numbers of those tables are the same after a merge and after a move.
#[test]
fn neither_command_writes_an_event() -> TestResult {
    let house = pair()?;
    house.thing("app", "Frame", "frame", "data", "bo")?;
    let count = "SELECT (SELECT count(*) FROM event) || '|' || (SELECT count(*) FROM memory) || '|' || (SELECT count(*) FROM task) || '|' || (SELECT count(*) FROM jot)";
    let before = house.cell(count)?;
    house.done(&["merge", "Gate Sister", "--into", "Gate Twin"])?;
    house.done(&["move", "Frame", "--from", "app", "--to", "lab"])?;
    assert_eq!(house.cell(count)?, before);
    Ok(())
}

// after a merge, `kioku thing` shows the thing that stayed with what it took, and the name that went leads there.
#[test]
fn after_a_merge_the_thing_that_stayed_shows_what_it_took() -> TestResult {
    let house = pair()?;
    house.done(&["merge", "Gate Sister", "--into", "Gate Twin"])?;
    let out = house.shows("pat", "house", &["Gate Sister", "--all"])?;
    assert!(out.stdout.contains("Gate Twin"), "{out:?}");
    let out = house.shows("pat", "house", &["Sister Gate", "--all"])?;
    assert!(out.stdout.contains("Gate Twin"), "{out:?}");
    assert!(out.stdout.contains("Gate note"), "{out:?}");
    Ok(())
}

// an agent tied to the drawer that a thing goes to cannot see the drawer that the alias came from: it is told about the other thing of
// its own drawer or that the alias is already there, and never the drawer of origin, its alias or the memory of there. What the database
// says to a raw write stays an error of the database, which `kioku wire` does not let through.
#[test]
fn an_agent_tied_to_a_drawer_does_not_hear_the_drawer_an_alias_came_from() -> TestResult {
    let house = Seeing::new()?;
    let note = house.save("tia", "app", "Hall note")?;
    let (yard_note, other_note) = (
        house.save("bo", "yard", "Yard note")?,
        house.save("bo", "yard", "Brake note")?,
    );
    let old = house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    let front = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let latch = house.thing("app", "Latch", "latch", "data", "bo")?;
    house.alias(&old, "Wicket", "wicket", Some(yard_note))?;
    let brake = house.thing("yard", "Brake", "brake", "machine", "bo")?;
    let strut = house.thing("app", "Strut", "strut", "data", "bo")?;
    house.alias(&brake, "Pedal", "pedal", Some(other_note))?;
    let (from, into) = (at("Old Gate", "yard"), at("Front Gate", "app"));
    house.done(&["merge", &from, "--into", &into])?;
    house.done(&["move", "Brake", "--from", "yard", "--to", "app"])?;
    assert_eq!(
        house.cell("SELECT thing || ':' || memory FROM thing_alias WHERE plain = 'wicket'")?,
        format!("{front}:{yard_note}")
    );
    assert_eq!(
        house.cell("SELECT thing || ':' || memory FROM thing_alias WHERE plain = 'pedal'")?,
        format!("{brake}:{other_note}")
    );
    for (thing, alias, plain) in [
        (&latch, "Wicket", "wicket"),
        (&front, "Wicket", "wicket"),
        (&strut, "Pedal", "pedal"),
        (&brake, "Pedal", "pedal"),
    ] {
        let written = house.sql(&format!(
            "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES ({thing}, '{alias}', '{plain}', {note}, 'tia')"
        ));
        assert!(
            written.is_err(),
            "the database accepted {alias} for {thing}"
        );
    }

    let before = house.dump()?;
    let wire = |pair: &str| -> Res<harness::Out> {
        house
            .sandbox
            .kioku(&["wire", &note.to_string(), "--alias", pair])
            .agent("tia")
            .run()
    };
    let hidden = |text: &str| {
        ![
            "yard",
            "docks",
            &format!("#{yard_note}"),
            &format!("#{other_note}"),
            "UNIQUE",
            "constraint",
            "thing_alias",
        ]
        .iter()
        .any(|word| text.contains(word))
    };
    let out = wire("Wicket = Latch")?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("Front Gate"), "{out:?}");
    assert!(hidden(&out.stderr), "{out:?}");
    let out = wire("Pedal = Strut")?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("Brake"), "{out:?}");
    assert!(hidden(&out.stderr), "{out:?}");
    for pair in ["Wicket = Front Gate", "Pedal = Brake"] {
        let out = wire(pair)?;
        assert_eq!(out.code, 0, "{pair}: {out:?}");
        assert!(out.stdout.contains("already there"), "{out:?}");
        assert!(hidden(&out.stdout), "{out:?}");
    }
    assert_eq!(
        house.dump()?,
        before,
        "an alias that was refused or was there wrote something"
    );
    Ok(())
}

/// Opens a task in drawer app and saves a note in it; gives the task and the number of the memory.
fn task_with_note(house: &Seeing) -> Res<(String, i64)> {
    let opened = house
        .sandbox
        .kioku(&[
            "open",
            "--drawer",
            "app",
            "--why",
            "Gate sags",
            "--",
            "Mend the gate",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let task = opened
        .stdout
        .split_whitespace()
        .nth(1)
        .ok_or("no task id")?
        .to_owned();
    let saved = house
        .sandbox
        .kioku(&[
            "save",
            "--task",
            &task,
            "--kind",
            "knowledge",
            "--",
            "Gate note",
            "The front gate sags near the hinge. The latch sticks too.",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let memory: i64 = saved
        .stdout
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("saved #"))
        .map(|rest| {
            rest.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .ok_or("no memory number")?
        .parse()?;
    Ok((task, memory))
}

/// All the rows of the map, as text.
fn map(house: &Seeing) -> Res<String> {
    let mut text = String::new();
    for (table, order) in [
        ("thing", "id"),
        ("thing_alias", "id"),
        ("mention", "memory, thing"),
        ("cable", "id"),
        ("thing_move", "id"),
    ] {
        text.push_str(&house.rows(table, order, "1")?);
    }
    Ok(text)
}

// mending the tasks of a drawer (`kioku admin relocate`) does not touch the map: the things, the aliases, the mentions, the cables and the
// moves are the same rows after it and after undoing it, and what points to the memory of the task still does.
#[test]
fn relocating_tasks_does_not_touch_the_map() -> TestResult {
    let house = Seeing::new()?;
    let (task, memory) = task_with_note(&house)?;
    let gate = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let latch = house.thing("app", "Latch", "latch", "data", "bo")?;
    house.mention_row(memory, &gate, "bo", 0)?;
    house.alias(&gate, "Main Gate", "main gate", Some(memory))?;
    house.memory_cable((&latch, "part_of", &gate, "done"), memory, "bo")?;
    let before = map(&house)?;
    assert_eq!(
        house.cell(&format!("SELECT drawer FROM memory WHERE id = {memory}"))?,
        "app"
    );

    let out = house
        .sandbox
        .kioku(&["admin", "relocate", &task, "--to", "yard", "--yes"])
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .starts_with(&format!("relocated {task} | from app to yard")),
        "{out:?}"
    );
    assert_eq!(
        house.cell(&format!("SELECT drawer FROM memory WHERE id = {memory}"))?,
        "yard"
    );
    assert_eq!(map(&house)?, before, "relocating the task changed the map");
    assert_eq!(house.drawer_of(&gate)?, "app");
    assert_eq!(house.cell("SELECT count(*) FROM thing_move")?, "0");
    assert_eq!(
        house.cell(&format!(
            "SELECT (SELECT count(*) FROM mention WHERE memory = {memory} AND retired_at IS NULL) || (SELECT count(*) FROM cable WHERE memory = {memory} AND retired_at IS NULL) || (SELECT count(*) FROM thing_alias WHERE memory = {memory})"
        ))?,
        "111"
    );
    assert_eq!(
        house.cell("SELECT count(*) FROM pragma_foreign_key_check")?,
        "0"
    );

    let out = house
        .sandbox
        .kioku(&["admin", "relocate", "--undo", "1", "--yes"])
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        house.cell(&format!("SELECT drawer FROM memory WHERE id = {memory}"))?,
        "app"
    );
    assert_eq!(
        map(&house)?,
        before,
        "undoing the relocation changed the map"
    );
    Ok(())
}
