//! The cables of `kioku thing` and a retirement with a phrase when things were merged or moved for real, by `kioku admin thing`: the
//! cables of the thing that goes are the ones of the thing that stays, the ones that joined the two are retired and name the one that
//! went by its stored name, and a retirement that names the old name finds the thing that stays.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use joining::at;
use seeing::{Res, Seeing};

/// The cables section of what `kioku thing` said: from the line `cables` to the line before `memories`.
fn section(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|line| !line.starts_with("cables"))
        .take_while(|line| !line.starts_with("memories"))
        .collect()
}

fn thing_of(house: &Seeing, agent: &str, args: &[&str]) -> Res<String> {
    Ok(house.shows(agent, "app", args)?.stdout)
}

/// The things of the merge of a gate: the one that goes, the one that stays and some others, all in app.
struct Gates {
    house: Seeing,
    gone: String,
    stays: String,
    motor: String,
    shed: String,
    log: String,
    first: i64,
    second: i64,
}

fn gates() -> Res<Gates> {
    let house = Seeing::new()?;
    let first = house.save("bo", "app", "Gate notes")?;
    let second = house.save("bo", "app", "Gate and motor notes")?;
    let gone = house.thing("app", "Old Gate", "old gate", "machine", "bo")?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let motor = house.thing("app", "Gate Motor", "gate motor", "machine", "bo")?;
    let shed = house.thing("app", "Shed", "shed", "site", "bo")?;
    let log = house.thing("app", "Gate Log", "gate log", "data", "bo")?;
    Ok(Gates {
        house,
        gone,
        stays,
        motor,
        shed,
        log,
        first,
        second,
    })
}

// J-A1: after a merge the thing that stays shows as its own the cables that passed, grouped and counted like any other (a union that
// both things said is one line with its origins), and the name of the thing that went, which is now an alias, shows the same.
#[test]
fn the_cables_that_passed_are_shown_as_the_ones_of_the_thing_that_stays() -> TestResult {
    let g = gates()?;
    let house = &g.house;
    let cable = |from: &str, kind: &str, to: &str, memory: i64| {
        house.memory_cable((from, kind, to, "done"), memory, "bo")
    };
    cable(&g.gone, "uses", &g.motor, g.first)?;
    cable(&g.stays, "uses", &g.motor, g.second)?;
    cable(&g.shed, "marks", &g.gone, g.first)?;
    cable(&g.stays, "produces", &g.log, g.first)?;
    let day = house.cell(&format!(
        "SELECT substr(created_at, 1, 10) FROM memory WHERE id = {}",
        g.first
    ))?;
    let before = thing_of(house, "bo", &["Front Gate", "--drawer", "app"])?;
    assert!(before.contains("cables (2):\n"), "{before}");

    house.done(&["merge", "Old Gate", "--into", "Front Gate"])?;

    let by_stays = thing_of(house, "bo", &["Front Gate", "--drawer", "app"])?;
    let lines = section(&by_stays);
    assert_eq!(lines.first(), Some(&"cables (3):"), "{by_stays}");
    for line in [
        "  Front Gate uses:".to_owned(),
        format!(
            "    Gate Motor (machine) | done | {day} | #{} (and 1 more origin)",
            g.second
        ),
        "  marks Front Gate:".to_owned(),
        format!("    Shed (site) | done | {day} | #{}", g.first),
        "  Front Gate produces:".to_owned(),
        format!("    Gate Log (data) | done | {day} | #{}", g.first),
    ] {
        assert!(lines.contains(&line.as_str()), "{line}: {by_stays}");
    }
    assert!(!by_stays.contains("retired cables"), "{by_stays}");
    let by_gone = thing_of(house, "bo", &["Old Gate", "--drawer", "app"])?;
    assert_eq!(by_gone, by_stays, "the old name shows the thing that stays");
    Ok(())
}

// J-A2: the cables that joined the two things are retired by the owner where they were and keep pointing at the thing that went: they
// do not show without the option, they count as retired, and with `--all-cables` they show once, retired by the owner, with no memory that
// denied them, naming the thing that went by its stored name.
#[test]
fn the_cables_that_joined_the_two_things_are_retired_and_name_the_one_that_went() -> TestResult {
    let g = gates()?;
    let house = &g.house;
    let cable = |from: &str, kind: &str, to: &str, memory: i64| {
        house.memory_cable((from, kind, to, "done"), memory, "bo")
    };
    cable(&g.gone, "part_of", &g.stays, g.first)?;
    cable(&g.stays, "marks", &g.gone, g.first)?;
    cable(&g.gone, "uses", &g.motor, g.first)?;
    let old = cable(&g.gone, "produces", &g.log, g.first)?;
    house.retire_cable(&old, "bo")?;
    let day = house.cell(&format!(
        "SELECT substr(created_at, 1, 10) FROM memory WHERE id = {}",
        g.first
    ))?;

    house.done(&["merge", "Old Gate", "--into", "Front Gate"])?;

    let plain = thing_of(house, "bo", &["Front Gate", "--drawer", "app"])?;
    assert!(plain.contains("cables (1):\n"), "{plain}");
    assert!(!plain.contains("part_of"), "{plain}");
    assert!(
        plain.contains(
            "retired cables: 3; kioku thing 'Front Gate:machine' --drawer app --all-cables shows them\n"
        ),
        "{plain}"
    );
    let all = thing_of(
        house,
        "bo",
        &["Front Gate", "--drawer", "app", "--all-cables"],
    )?;
    let lines = section(&all);
    assert_eq!(lines.first(), Some(&"cables (1 live, 3 retired):"), "{all}");
    let joined = format!("| done | {day} | #{} | retired", g.first);
    let mut seen: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.contains("Old Gate"))
        .collect();
    seen.sort_unstable();
    let expected = [
        format!("    Old Gate (machine) {joined} {day} by pat"),
        format!("    Old Gate (machine) {joined} {day} by pat"),
    ];
    assert_eq!(seen, expected, "{all}");
    assert!(
        lines.contains(&"  part_of Front Gate:") && lines.contains(&"  Front Gate marks:"),
        "{all}"
    );
    assert!(
        lines.contains(
            &format!(
                "    Gate Log (data) | done | {day} | #{} | retired {day} by bo",
                g.first
            )
            .as_str()
        ),
        "{all}"
    );
    assert!(!all.contains(" from #"), "no memory denied them: {all}");
    let mut header = "";
    let mut shown: Vec<(&str, &str)> = Vec::new();
    for line in lines.iter().skip(1) {
        if line.starts_with("    ") {
            shown.push((header, line));
        } else {
            header = line;
        }
    }
    let mut unique = shown.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), shown.len(), "a line came out twice: {all}");
    assert_eq!(shown.len(), 4, "{all}");
    Ok(())
}

// J-A2: a thing that went from a drawer that the viewer does not see is not named, and what only it had does not count: an agent tied to
// app sees the cables of the thing that stays that are in app, and none that has a thing of yard.
#[test]
fn a_cable_of_the_thing_that_went_with_a_thing_the_viewer_does_not_see_is_not_shown() -> TestResult
{
    let house = Seeing::new()?;
    let note = house.save("bo", "app", "Gate notes")?;
    let gone = house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let motor = house.thing("app", "Gate Motor", "gate motor", "machine", "bo")?;
    let oven = house.thing("yard", "Oven", "oven", "machine", "bo")?;
    let cable =
        |from: &str, kind: &str, to: &str| house.memory_cable((from, kind, to, "done"), note, "bo");
    cable(&gone, "part_of", &stays)?;
    cable(&gone, "uses", &motor)?;
    cable(&gone, "uses", &oven)?;

    house.done(&["merge", &at("Old Gate", "yard"), "--into", "Front Gate"])?;

    let bo = thing_of(&house, "bo", &["Front Gate", "--drawer", "app"])?;
    assert!(bo.contains("cables (2):\n"), "{bo}");
    assert!(bo.contains("retired cables: 1; "), "{bo}");
    let tied = thing_of(&house, "tia", &["Front Gate", "--drawer", "app"])?;
    assert!(tied.contains("cables (1):\n"), "{tied}");
    assert!(!tied.contains("Oven"), "{tied}");
    assert!(!tied.contains("retired cables"), "{tied}");
    let all = thing_of(
        &house,
        "tia",
        &["Front Gate", "--drawer", "app", "--all-cables"],
    )?;
    assert!(all.contains("cables (1):\n"), "{all}");
    assert!(!all.contains("yard") && !all.contains("Oven"), "{all}");
    assert!(!all.contains("retired"), "{all}");
    Ok(())
}

// J-A3: a retirement with a phrase that names the old name finds the thing that stays: the cable that passed is retired, the answer
// names the thing that stays, and the mention that only that cable held in the memory that said it is retired with it.
#[test]
fn a_retirement_with_the_old_name_retires_the_cable_that_passed_and_cleans_the_mention()
-> TestResult {
    let g = gates()?;
    let house = &g.house;
    let denial = house.save("bo", "app", "Old Gate no longer feeds Gate Motor")?;
    let cable = house.memory_cable((&g.gone, "uses", &g.motor, "done"), g.first, "bo")?;
    house.mention_row(g.first, &g.gone, "bo", 1)?;
    house.mention_row(g.first, &g.motor, "bo", 1)?;
    house.done(&["merge", "Old Gate", "--into", "Front Gate"])?;
    assert_eq!(
        house.mentions_of(g.first)?,
        format!("{}/1/1 {}/1/1", g.stays, g.motor)
    );
    let day = house.cell(&format!(
        "SELECT substr(created_at, 1, 10) FROM memory WHERE id = {}",
        g.first
    ))?;
    let spec = "Old Gate | uses | Gate Motor | Old Gate no longer feeds Gate Motor";

    let out = {
        let number = denial.to_string();
        house
            .sandbox
            .kioku(&["wire", &number, "--retire", spec])
            .agent("bo")
            .run()?
    };

    assert_eq!(out.code, 0, "{out:?}");
    let expected = format!(
        "wired #{denial} | things 0 | cables 0 | retired 1 | aliases 0\n  retired Front Gate | uses | Gate Motor | done | {day} | declared by bo | from #{}\n  mention retired Front Gate | #{}\n  mention retired Gate Motor | #{}\n",
        g.first, g.first, g.first
    );
    assert_eq!(out.stdout, expected, "{out:?}");
    assert!(!out.stdout.contains("Old Gate"), "{out:?}");
    assert_eq!(
        house.cable_ends(&cable)?,
        format!("{}>{}:0:bo", g.stays, g.motor)
    );
    assert_eq!(
        house.cell(&format!(
            "SELECT retired_from || '|' || retired_phrase FROM cable WHERE id = {cable}"
        ))?,
        format!("{denial}|Old Gate no longer feeds Gate Motor")
    );
    assert_eq!(
        house.mentions_of(g.first)?,
        format!("{}/1/0 {}/1/0", g.stays, g.motor)
    );
    Ok(())
}

// J-A3: when another live cable of the memory that said it still holds the thing that stays, the mention of that thing in that memory is
// not retired and the answer does not say so; the mention of the thing that only the retired cable held is.
#[test]
fn another_live_cable_of_the_origin_keeps_the_mention_of_the_thing_that_stays() -> TestResult {
    let g = gates()?;
    let house = &g.house;
    let denial = house.save("bo", "app", "Old Gate no longer feeds Gate Motor")?;
    house.memory_cable((&g.gone, "uses", &g.motor, "done"), g.first, "bo")?;
    house.memory_cable((&g.gone, "produces", &g.log, "done"), g.first, "bo")?;
    for thing in [&g.gone, &g.motor, &g.log] {
        house.mention_row(g.first, thing, "bo", 1)?;
    }
    house.done(&["merge", "Old Gate", "--into", "Front Gate"])?;
    let spec = "Old Gate | uses | Gate Motor | Old Gate no longer feeds Gate Motor";
    let number = denial.to_string();
    let out = house
        .sandbox
        .kioku(&["wire", &number, "--retire", spec])
        .agent("bo")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|l| l == format!("  mention retired Gate Motor | #{}", g.first)),
        "{out:?}"
    );
    assert!(
        !out.stdout.contains("mention retired Front Gate"),
        "{out:?}"
    );
    assert_eq!(
        house.mentions_of(g.first)?,
        format!("{}/1/1 {}/1/0 {}/1/1", g.stays, g.motor, g.log)
    );
    Ok(())
}

// J-A4: a thing moved to another drawer shows its cables as it did, and a retirement with a phrase from a memory of the old drawer finds
// it with the new drawer after an at sign, and not without it.
#[test]
fn a_moved_thing_shows_its_cables_and_is_retired_with_its_new_drawer() -> TestResult {
    let house = Seeing::new()?;
    let note = house.save("bo", "app", "Kiln notes")?;
    let denial = house.save("bo", "app", "Pottery Kiln no longer feeds Rack")?;
    let kiln = house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let rack = house.thing("app", "Rack", "rack", "data", "bo")?;
    let shed = house.thing("app", "Shed", "shed", "site", "bo")?;
    let cable = house.memory_cable((&kiln, "uses", &rack, "done"), note, "bo")?;
    let old = house.memory_cable((&kiln, "marks", &shed, "done"), note, "bo")?;
    house.retire_cable(&old, "bo")?;
    let before = thing_of(&house, "bo", &["Pottery Kiln", "--drawer", "app"])?;
    assert!(before.contains("cables (1):\n"), "{before}");

    house.done(&["move", "Pottery Kiln", "--from", "app", "--to", "yard"])?;

    let after = thing_of(&house, "bo", &["Pottery Kiln", "--drawer", "yard"])?;
    // The memory of app names the thing by its title while it lives in app, and no longer once it lives in yard (rule
    // N2: a text names the things of the drawer of its memory and of home).
    let named = format!(
        "memories (1):\n  #{denial} | {} | drawer app | Pottery Kiln no longer feeds Rack\n",
        house.cell(&format!(
            "SELECT substr(created_at, 1, 10) FROM memory WHERE id = {denial}"
        ))?
    );
    assert!(before.ends_with(&named), "{before}");
    assert_eq!(
        after,
        before
            .replace(&named, "memories: none\n")
            .replace("drawer app", "drawer yard")
    );
    let spec = "Pottery Kiln | uses | Rack | Pottery Kiln no longer feeds Rack";
    let number = denial.to_string();
    let lost = house
        .sandbox
        .kioku(&["wire", &number, "--retire", spec])
        .agent("bo")
        .run()?;
    assert_eq!(lost.code, 1, "{lost:?}");
    assert_eq!(house.cable_ends(&cable)?, format!("{kiln}>{rack}:1:-"));
    let kiln_there = at("Pottery Kiln", "yard");
    let there = format!("{kiln_there} | uses | Rack | Pottery Kiln no longer feeds Rack");
    let shown = format!("  retired {kiln_there} | uses | Rack | done | ");
    let found = house
        .sandbox
        .kioku(&["wire", &number, "--retire", &there])
        .agent("bo")
        .run()?;
    assert_eq!(found.code, 0, "{found:?}");
    assert!(
        found.stdout.lines().any(|l| l.starts_with(&shown)),
        "{found:?}"
    );
    assert_eq!(house.cable_ends(&cable)?, format!("{kiln}>{rack}:0:bo"));
    Ok(())
}
