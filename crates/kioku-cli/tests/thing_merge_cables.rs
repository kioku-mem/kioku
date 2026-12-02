//! `kioku admin thing merge` and the cables: the live ones pass to the thing that stays, the ones that were retired pass as they are,
//! what would stay with itself is retired where it is, what would repeat a live cable is retired and passes, and what only looks like
//! a repeat is not one.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use joining::at;
use seeing::Seeing;

// the cables of the thing that goes: a live one passes by either end, a retired one passes with its hour, one that joins the two
// stays where it is (retired when it was live), and the line counts them; a retired one that has a live twin in the other thing passes
// as it is and is not retired again. The cables keep all else.
#[test]
fn the_cables_pass_and_the_ones_that_would_stay_with_itself_are_retired() -> TestResult {
    let house = Seeing::new()?;
    let (m1, m2) = (
        house.save("bo", "app", "Gate note")?,
        house.save("bo", "app", "Shed note")?,
    );
    let gone = house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let shed = house.thing("app", "Shed", "shed", "site", "bo")?;
    let works = house.thing("app", "Hinge Works", "hinge works", "company", "bo")?;
    let paper =
        |from: &str, kind: &str, to: &str| house.paper_cable((from, kind, to, "done"), "plan.md");
    let by_memory = |from: &str, kind: &str, to: &str, memory: i64| {
        house.memory_cable((from, kind, to, "done"), memory, "bo")
    };
    let live_by_start = paper(&gone, "uses", &shed)?;
    let live_by_end = paper(&works, "leads_to", &gone)?;
    let alone_one = paper(&gone, "part_of", &stays)?;
    let alone_two = paper(&stays, "marks", &gone)?;
    let old = by_memory(&gone, "done_by", &shed, m2)?;
    house.retire_cable(&old, "bo")?;
    let old_hour = house.cell(&format!("SELECT retired_at FROM cable WHERE id = {old}"))?;
    let _live_twin_of_old = by_memory(&stays, "done_by", &shed, m2)?;
    let old_union = by_memory(&gone, "replaces", &stays, m1)?;
    house.retire_cable(&old_union, "bo")?;
    let by_cable_memory = by_memory(&gone, "notifies", &shed, m1)?;
    let kept = house.cables_kept()?;
    let outside = house.outside()?;
    let count = house.cell("SELECT count(*) FROM cable")?;

    let from = at("Old Gate:machine", "yard");
    let out = house.done(&["merge", &from, "--into", "Front Gate"])?;

    assert_eq!(
        out.stdout,
        "merged Old Gate | machine | drawer yard | into Front Gate | machine | drawer app | cables 3 | retired 2 | mentions 0 | aliases 1\n  retired | to itself 2 | repeated 0\n"
    );
    assert_eq!(house.cell("SELECT count(*) FROM cable")?, count);
    assert_eq!(
        house.cables_kept()?,
        kept,
        "a cable changed more than its ends"
    );
    let to_stays = |from: &str, to: &str, live: u8, who: &str| format!("{from}>{to}:{live}:{who}");
    let expected = [
        (&live_by_start, to_stays(&stays, &shed, 1, "-")),
        (&live_by_end, to_stays(&works, &stays, 1, "-")),
        (&alone_one, to_stays(&gone, &stays, 0, "pat")),
        (&alone_two, to_stays(&stays, &gone, 0, "pat")),
        (&old, to_stays(&stays, &shed, 0, "bo")),
        (&old_union, to_stays(&gone, &stays, 0, "bo")),
        (&by_cable_memory, to_stays(&stays, &shed, 1, "-")),
    ];
    for (id, ends) in expected {
        assert_eq!(house.cable_ends(id)?, ends, "cable {id}");
    }
    assert_eq!(
        house.cell(&format!("SELECT retired_at FROM cable WHERE id = {old}"))?,
        old_hour,
        "a cable retired before keeps its hour"
    );
    let marked = house.cell(&format!(
        "SELECT count(*) FROM cable WHERE id IN ({alone_one}, {alone_two}) \
         AND retired_from IS NULL AND retired_phrase IS NULL AND retired_phrase2 IS NULL"
    ))?;
    assert_eq!(marked, "2", "a retirement of a merge has no phrase");
    house.recent(&format!(
        "(SELECT min(retired_at) FROM cable WHERE id IN ({alone_one}, {alone_two}))"
    ))?;
    assert_eq!(house.outside()?, outside);
    Ok(())
}

// a live cable of the thing that goes that would repeat a live cable of the thing that stays (the same ends, kind, state, memory or paper
// and agent) is retired and passes retired; one that differs in the state, the agent, the memory, the paper, the kind or the direction is
// not a repeat and passes live; the cables of two other things are not touched.
#[test]
fn a_cable_that_would_repeat_another_is_retired_and_passes_and_one_that_only_looks_like_it_is_not()
-> TestResult {
    let house = Seeing::new()?;
    let (m1, m2) = (
        house.save("bo", "app", "Gate note")?,
        house.save("bo", "app", "Shed note")?,
    );
    let gone = house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let shed = house.thing("app", "Shed", "shed", "site", "bo")?;
    let works = house.thing("app", "Hinge Works", "hinge works", "company", "bo")?;
    let oven = house.thing("yard", "Oven", "oven", "machine", "bo")?;
    let (lamp, rail) = (
        house.thing("app", "Latch", "latch", "data", "bo")?,
        house.thing("app", "Rail", "rail", "data", "bo")?,
    );
    let paper = |from: &str, kind: &str, to: &str, state: &str, paper: &str| {
        house.paper_cable((from, kind, to, state), paper)
    };
    let by_memory = |from: &str, kind: &str, to: &str, memory: i64, agent: &str| {
        house.memory_cable((from, kind, to, "done"), memory, agent)
    };
    let live_by_start = paper(&gone, "uses", &shed, "done", "plan.md")?;
    let look_state = paper(&stays, "uses", &shed, "decided", "plan.md")?;
    let repeated = paper(&gone, "uses", &oven, "done", "doc.md")?;
    let _twin = paper(&stays, "uses", &oven, "done", "doc.md")?;
    let repeated_memory = by_memory(&gone, "notifies_via", &works, m2, "bo")?;
    let _twin_memory = by_memory(&stays, "notifies_via", &works, m2, "bo")?;
    let look_agent = (
        by_memory(&gone, "links_to", &shed, m1, "bo")?,
        by_memory(&stays, "links_to", &shed, m1, "ana")?,
    );
    let look_memory = (
        by_memory(&gone, "links_to", &works, m1, "bo")?,
        by_memory(&stays, "links_to", &works, m2, "bo")?,
    );
    let look_paper = (
        paper(&gone, "produces", &oven, "done", "plan.md")?,
        paper(&stays, "produces", &oven, "done", "other.md")?,
    );
    let look_kind = (
        paper(&gone, "depends_on", &works, "done", "plan.md")?,
        paper(&stays, "uses", &works, "done", "plan.md")?,
    );
    let look_way = (
        by_memory(&gone, "located_in", &works, m2, "bo")?,
        by_memory(&works, "located_in", &stays, m2, "bo")?,
    );
    let repeated_by_end = paper(&oven, "leads_to", &gone, "done", "plan.md")?;
    let _twin_by_end = paper(&oven, "leads_to", &stays, "done", "plan.md")?;
    let apart = paper(&lamp, "uses", &rail, "done", "plan.md")?;
    let kept = house.cables_kept()?;

    let out = house.done(&["merge", &at("Old Gate", "yard"), "--into", "Front Gate"])?;

    assert_eq!(
        out.stdout,
        "merged Old Gate | machine | drawer yard | into Front Gate | machine | drawer app | cables 6 | retired 3 | mentions 0 | aliases 1\n  retired | to itself 0 | repeated 3\n"
    );
    assert_eq!(
        house.cables_kept()?,
        kept,
        "a cable changed more than its ends"
    );
    let to_stays = |from: &str, to: &str, live: u8, who: &str| format!("{from}>{to}:{live}:{who}");
    let expected = [
        (&live_by_start, to_stays(&stays, &shed, 1, "-")),
        (&look_state, to_stays(&stays, &shed, 1, "-")),
        (&repeated, to_stays(&stays, &oven, 0, "pat")),
        (&repeated_memory, to_stays(&stays, &works, 0, "pat")),
        (&look_agent.0, to_stays(&stays, &shed, 1, "-")),
        (&look_agent.1, to_stays(&stays, &shed, 1, "-")),
        (&look_memory.0, to_stays(&stays, &works, 1, "-")),
        (&look_memory.1, to_stays(&stays, &works, 1, "-")),
        (&look_paper.0, to_stays(&stays, &oven, 1, "-")),
        (&look_paper.1, to_stays(&stays, &oven, 1, "-")),
        (&look_kind.0, to_stays(&stays, &works, 1, "-")),
        (&look_kind.1, to_stays(&stays, &works, 1, "-")),
        (&look_way.0, to_stays(&stays, &works, 1, "-")),
        (&look_way.1, to_stays(&works, &stays, 1, "-")),
        (&repeated_by_end, to_stays(&oven, &stays, 0, "pat")),
        (&apart, to_stays(&lamp, &rail, 1, "-")),
    ];
    for (id, ends) in expected {
        assert_eq!(house.cable_ends(id)?, ends, "cable {id}");
    }
    Ok(())
}

// the thing that stays is not touched when a cable of the thing that goes names it by the other end, and a cable that stays with
// itself in a merge the other way round is counted by the number it has, not by the end it is on.
#[test]
fn a_cable_that_repeats_one_of_the_other_by_its_to_end_is_retired_and_passes() -> TestResult {
    let house = Seeing::new()?;
    let gone = house.thing("app", "Cask", "cask", "machine", "bo")?;
    let stays = house.thing("app", "Barrel", "barrel", "machine", "bo")?;
    let tap = house.thing("app", "Tap", "tap", "machine", "bo")?;
    let first = house.paper_cable((&tap, "leads_to", &gone, "done"), "plan.md")?;
    let second = house.paper_cable((&tap, "leads_to", &stays, "done"), "plan.md")?;

    let out = house.done(&["merge", "Cask", "--into", "Barrel"])?;

    assert_eq!(
        out.stdout,
        "merged Cask | machine | drawer app | into Barrel | machine | drawer app | cables 0 | retired 1 | mentions 0 | aliases 1\n  retired | to itself 0 | repeated 1\n"
    );
    assert_eq!(house.cable_ends(&first)?, format!("{tap}>{stays}:0:pat"));
    assert_eq!(house.cable_ends(&second)?, format!("{tap}>{stays}:1:-"));
    Ok(())
}

// a cable of the thing that stays that was retired is not a twin: the live cable of the thing that goes passes live, and the retired one
// stays as it was.
#[test]
fn a_retired_cable_of_the_thing_that_stays_is_not_a_twin() -> TestResult {
    let house = Seeing::new()?;
    let gone = house.thing("app", "Pail", "pail", "machine", "bo")?;
    let stays = house.thing("app", "Bucket", "bucket", "machine", "bo")?;
    let tap = house.thing("app", "Tap", "tap", "machine", "bo")?;
    let live = house.paper_cable((&gone, "uses", &tap, "done"), "plan.md")?;
    let old = house.paper_cable((&stays, "uses", &tap, "done"), "plan.md")?;
    house.retire_cable(&old, "pat")?;

    let out = house.done(&["merge", "Pail", "--into", "Bucket"])?;

    assert_eq!(
        out.stdout,
        "merged Pail | machine | drawer app | into Bucket | machine | drawer app | cables 1 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(house.cable_ends(&live)?, format!("{stays}>{tap}:1:-"));
    assert_eq!(house.cable_ends(&old)?, format!("{stays}>{tap}:0:pat"));
    Ok(())
}
