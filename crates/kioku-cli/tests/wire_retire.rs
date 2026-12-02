//! `kioku wire --retire`: it retires the live cables of the memory with a union, whatever their state and whoever said them, and
//! touches no cable of another memory, of a paper, of another kind or the other way round; with no live cable it refuses.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::{first_line, has_whole_line, lines, options};
use harness::TestResult;
use wiring::Map;

fn counts(memory: i64, cables: usize, retired: usize) -> String {
    format!("wired #{memory} | things 0 | cables {cables} | retired {retired} | aliases 0")
}

fn alive(map: &Map) -> Result<String, Box<dyn std::error::Error>> {
    map.text("SELECT ifnull(group_concat(id), '') FROM (SELECT id FROM cable WHERE retired_at IS NULL ORDER BY id)")
}

struct Seed {
    map: Map,
    lines: i64,
    again: i64,
    nothing: i64,
    delta: i64,
}

// four memories and eight cables: two of the union to retire (said by two agents, in two states), one the other way round, one of
// another kind, one of another memory, one of a paper, and two of other unions.
fn seed() -> Result<Seed, Box<dyn std::error::Error>> {
    let map = Map::new()?;
    map.hand_things(
        "machine",
        &[
            ("app", "Alpha Unit"),
            ("app", "Beta Unit"),
            ("app", "Gamma Unit"),
            ("app", "Delta Unit"),
        ],
    )?;
    let ids = ["alpha unit", "beta unit", "gamma unit", "delta unit"]
        .iter()
        .map(|plain| map.thing("app", plain, "machine"))
        .collect::<Result<Vec<_>, _>>()?;
    let [a, b, c, d] = ids.as_slice() else {
        return Err("four things".into());
    };
    let lines = map.say(
        "bo",
        "app",
        "Line notes",
        "Alpha Unit feeds Beta Unit. Beta Unit feeds Gamma Unit. Delta Unit stands apart.",
    )?;
    let again = map.say(
        "bo",
        "app",
        "Line again",
        "Alpha Unit feeds Beta Unit again, says another note",
    )?;
    let nothing = map.say(
        "bo",
        "app",
        "Nothing here",
        "Alpha Unit and Beta Unit are in the shop",
    )?;
    let delta = map.say("bo", "app", "Delta notes", "Delta Unit feeds Alpha Unit")?;
    map.hand_cable((a, "uses", b, "done"), lines, "ana")?;
    map.hand_cable((a, "uses", b, "trial"), lines, "tia")?;
    map.hand_cable((b, "uses", a, "trial"), lines, "bo")?;
    map.hand_cable((a, "produces", b, "done"), lines, "bo")?;
    map.hand_cable((a, "uses", b, "done"), again, "bo")?;
    map.hand(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES ({a}, 'uses', {b}, 'decided', 'plan.md', 'a phrase of the paper', '2026-06-10', 'pat')"
    ))?;
    map.hand_cable((b, "uses", c, "done"), lines, "bo")?;
    map.hand_cable((d, "uses", a, "done"), delta, "bo")?;
    Ok(Seed {
        map,
        lines,
        again,
        nothing,
        delta,
    })
}

// it retires the live cables of the memory with that union, whoever said them, in the name of who retires and with no phrase that
// contradicts; each retired cable has its line; nothing else is touched, and what is retired is not deleted.
#[test]
fn it_retires_the_cables_of_this_memory_with_that_union_and_no_others() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let out = map.wired(
        "bo",
        s.lines,
        &["--retire", "Alpha Unit | uses | Beta Unit"],
    )?;
    assert_eq!(first_line(&out), counts(s.lines, 0, 2));
    let day = map.day(s.lines)?;
    assert!(
        has_whole_line(
            &out,
            &format!("  retired Alpha Unit | uses | Beta Unit | done | {day} | declared by ana")
        ),
        "{out:?}"
    );
    assert!(
        has_whole_line(
            &out,
            &format!("  retired Alpha Unit | uses | Beta Unit | trial | {day} | declared by tia")
        ),
        "{out:?}"
    );
    assert_eq!(lines(&out, "  retired ").len(), 2);
    assert_eq!(
        map.text("SELECT group_concat(id) FROM (SELECT id FROM cable WHERE retired_at IS NOT NULL ORDER BY id)")?,
        "1,2"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM cable WHERE id IN (1, 2) AND retired_by = 'bo' AND retired_from IS NULL AND retired_phrase IS NULL AND retired_phrase2 IS NULL")?,
        "2"
    );
    assert_eq!(alive(map)?, "3,4,5,6,7,8");
    assert_eq!(map.text("SELECT count(*) FROM cable")?, "8");
    let formed = map.text("SELECT count(*) FROM cable WHERE retired_at IS NOT NULL AND retired_at NOT GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z'")?;
    assert_eq!(formed, "0");
    Ok(())
}

// with no live cable of the memory with that union the order is refused naming the memory and the union, and nothing is written; a
// cable of a paper or of another memory does not count; a side that does not exist is not made.
#[test]
fn a_union_with_no_live_cable_of_the_memory_is_refused() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    map.wired(
        "bo",
        s.lines,
        &["--retire", "Alpha Unit | uses | Beta Unit"],
    )?;
    let again = map.bad_retire("bo", s.lines, "Alpha Unit | uses | Beta Unit", 1)?;
    for word in [
        format!("#{}", s.lines),
        "Alpha Unit".to_owned(),
        "Beta Unit".to_owned(),
    ] {
        assert!(again.stderr.contains(&word), "{word}: {again:?}");
    }
    map.bad_retire("bo", s.nothing, "Alpha Unit | uses | Beta Unit", 1)?;
    map.bad_retire("bo", s.lines, "Gamma Unit | uses | Beta Unit", 1)?;
    assert_eq!(alive(map)?, "3,4,5,6,7,8");
    let ghost = map.bad_retire("bo", s.lines, "Ghost Unit | uses | Beta Unit", 1)?;
    assert!(ghost.stderr.contains("Ghost Unit"), "{ghost:?}");
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'ghost unit'")?,
        "0"
    );
    let other = map.wired(
        "ana",
        s.again,
        &["--retire", "Alpha Unit | uses | Beta Unit"],
    )?;
    assert_eq!(first_line(&other), counts(s.again, 0, 1));
    assert_eq!(
        map.text("SELECT retired_by FROM cable WHERE id = 5")?,
        "ana"
    );
    map.bad_retire("bo", s.again, "Alpha Unit | uses | Beta Unit", 1)?;
    assert_eq!(
        map.text("SELECT count(*) FROM cable WHERE paper = 'plan.md' AND retired_at IS NULL")?,
        "1"
    );
    Ok(())
}

// a worker does not retire; a retirement and a cable in one order are all or nothing, in either order of the options, and two
// retirements of which one has no live cable retire none.
#[test]
fn a_retirement_is_all_or_nothing() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let worker = map.bad_retire("wil", s.lines, "Beta Unit | uses | Gamma Unit", 1)?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    for args in [
        [
            "--retire",
            "Beta Unit | uses | Gamma Unit",
            "--cable",
            "Alpha Unit | uses | Gamma Unit | done | not in the memory at all",
        ],
        [
            "--cable",
            "Alpha Unit | uses | Gamma Unit | done | not in the memory at all",
            "--retire",
            "Beta Unit | uses | Gamma Unit",
        ],
    ] {
        map.rejected("bo", s.lines, &args, 1)?;
    }
    assert_eq!(alive(map)?, "1,2,3,4,5,6,7,8");
    for args in [
        [
            "--retire",
            "Beta Unit | uses | Gamma Unit",
            "--retire",
            "Gamma Unit | uses | Beta Unit",
        ],
        [
            "--retire",
            "Gamma Unit | uses | Beta Unit",
            "--retire",
            "Beta Unit | uses | Gamma Unit",
        ],
    ] {
        map.rejected("bo", s.lines, &args, 1)?;
    }
    assert_eq!(alive(map)?, "1,2,3,4,5,6,7,8");
    Ok(())
}

// the retirement goes before the cable that the same order says: the same union is retired and written new, not already there.
#[test]
fn the_retirement_goes_before_the_new_cable() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let out = map.wired(
        "bo",
        s.lines,
        &[
            "--retire",
            "Beta Unit | uses | Gamma Unit",
            "--cable",
            "Beta Unit | uses | Gamma Unit | done | Beta Unit feeds Gamma Unit",
        ],
    )?;
    assert_eq!(first_line(&out), counts(s.lines, 1, 1));
    assert!(!out.stdout.contains("already there"), "{out:?}");
    assert_eq!(
        map.text(&format!("SELECT count(*) FROM cable WHERE memory = {} AND kind = 'uses' AND state = 'done' AND retired_at IS NULL AND from_thing = (SELECT id FROM thing WHERE plain = 'beta unit') AND to_thing = (SELECT id FROM thing WHERE plain = 'gamma unit')", s.lines))?,
        "1"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM cable WHERE id = 7 AND retired_at IS NOT NULL")?,
        "1"
    );
    Ok(())
}

// the same union twice in one order is the same rows, retired and counted once, written the same or differently (capitals, an
// alias).
#[test]
fn two_retirements_of_one_union_are_counted_once() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let same = map.wired(
        "bo",
        s.delta,
        &options(
            "--retire",
            &[
                "Delta Unit | uses | Alpha Unit",
                "Delta Unit | uses | Alpha Unit",
            ],
        )
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>(),
    )?;
    assert_eq!(first_line(&same), counts(s.delta, 0, 1));
    assert_eq!(lines(&same, "  retired ").len(), 1, "{same:?}");
    let yan = map.thing("app", "alpha unit", "machine")?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, agent) VALUES ({yan}, 'The Alpha', 'the alpha', 'pat')"
    ))?;
    map.hand_cable(
        (
            &map.thing("app", "beta unit", "machine")?,
            "marks",
            &yan,
            "done",
        ),
        s.lines,
        "bo",
    )?;
    let written = map.wired(
        "bo",
        s.lines,
        &[
            "--retire",
            "Beta Unit | marks | Alpha Unit",
            "--retire",
            "BETA UNIT | marks | The Alpha",
        ],
    )?;
    assert_eq!(first_line(&written), counts(s.lines, 0, 1));
    assert_eq!(lines(&written, "  retired ").len(), 1, "{written:?}");
    Ok(())
}

// two retirements of the same two things with another kind of cable are two unions: both cables are retired and the first line
// counts both; the cable of a kind that was not written stays.
#[test]
fn two_retirements_of_the_same_things_with_another_kind_retire_both() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let out = map.wired(
        "bo",
        s.lines,
        &[
            "--retire",
            "Alpha Unit | uses | Beta Unit",
            "--retire",
            "Alpha Unit | produces | Beta Unit",
        ],
    )?;
    assert_eq!(first_line(&out), counts(s.lines, 0, 3));
    assert_eq!(lines(&out, "  retired ").len(), 3, "{out:?}");
    assert!(
        lines(&out, "  retired ")
            .iter()
            .any(|line| line.starts_with("  retired Alpha Unit | produces | Beta Unit | done |")),
        "{out:?}"
    );
    assert_eq!(alive(map)?, "3,5,6,7,8");
    Ok(())
}
