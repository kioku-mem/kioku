//! `kioku wire --retire` with a phrase: a memory denies the cables that another memory said, with a phrase of its own that names
//! both sides; it retires the live cables of the union that the caller may write, in the world of the memory, and notes which
//! memory denies them and with what phrase.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::{first_line, has_whole_line, lines};
use harness::TestResult;
use wiring::Map;

const DENIAL: &str = "Alpha Unit no longer feeds Beta Unit";
const UNION: &str = "Alpha Unit | uses | Beta Unit";

fn counts(memory: i64, cables: usize, retired: usize) -> String {
    format!("wired #{memory} | things 0 | cables {cables} | retired {retired} | aliases 0")
}

fn alive(map: &Map) -> Result<String, Box<dyn std::error::Error>> {
    map.text("SELECT ifnull(group_concat(id), '') FROM (SELECT id FROM cable WHERE retired_at IS NULL ORDER BY id)")
}

fn retired(map: &Map) -> Result<String, Box<dyn std::error::Error>> {
    map.text("SELECT ifnull(group_concat(id), '') FROM (SELECT id FROM cable WHERE retired_at IS NOT NULL ORDER BY id)")
}

fn by_hand_mention(map: &Map, memory: i64, thing: &str, by_cable: u8) -> TestResult {
    map.hand(&format!(
        "INSERT INTO mention (memory, thing, agent, by_cable) VALUES ({memory}, {thing}, 'bo', {by_cable})"
    ))
}

struct Seed {
    map: Map,
    old: i64,
    again: i64,
    deny: i64,
    yard: i64,
}

// four memories in two drawers and ten cables: five of the union to retire (two memories of the order's drawer, the order's own
// memory and one of another drawer), the union the other way round, another kind, a paper, another union and one of the other
// drawer's; with the mentions that the cables hold and one said by hand.
fn seed() -> Result<Seed, Box<dyn std::error::Error>> {
    let map = Map::new()?;
    // saved before the things exist, so that saving wires none of them
    let old = map.say(
        "bo",
        "app",
        "Line notes",
        "Alpha Unit feeds Beta Unit. Beta Unit feeds Gamma Unit.",
    )?;
    let again = map.say(
        "bo",
        "app",
        "Line again",
        "Alpha Unit feeds Beta Unit again, says another note",
    )?;
    let deny = map.say(
        "bo",
        "app",
        "Line denied",
        "Alpha Unit no longer feeds Beta Unit since March. Dock Crane stays in the yard. Beta Unit feeds Gamma Unit still.",
    )?;
    let yard = map.say(
        "bo",
        "yard",
        "Yard notes",
        "Alpha Unit feeds Beta Unit in the yard too",
    )?;
    map.hand_things(
        "machine",
        &[
            ("app", "Alpha Unit"),
            ("app", "Beta Unit"),
            ("app", "Gamma Unit"),
            ("yard", "Dock Crane"),
        ],
    )?;
    let a = map.thing("app", "alpha unit", "machine")?;
    let b = map.thing("app", "beta unit", "machine")?;
    let c = map.thing("app", "gamma unit", "machine")?;
    let dock = map.thing("yard", "dock crane", "machine")?;
    map.hand_cable((&a, "uses", &b, "done"), old, "ana")?;
    map.hand_cable((&a, "uses", &b, "trial"), old, "tia")?;
    map.hand_cable((&b, "uses", &a, "trial"), old, "bo")?;
    map.hand_cable((&a, "produces", &b, "done"), old, "bo")?;
    map.hand_cable((&a, "uses", &b, "done"), again, "bo")?;
    map.hand(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES ({a}, 'uses', {b}, 'decided', 'plan.md', 'a phrase of the paper', '2026-06-10', 'pat')"
    ))?;
    map.hand_cable((&b, "uses", &c, "done"), old, "bo")?;
    map.hand_cable((&a, "uses", &b, "done"), deny, "bo")?;
    map.hand_cable((&a, "uses", &b, "done"), yard, "bo")?;
    map.hand_cable((&dock, "uses", &a, "done"), yard, "bo")?;
    for (memory, thing) in [
        (old, &a),
        (old, &b),
        (old, &c),
        (again, &b),
        (deny, &a),
        (deny, &b),
        (yard, &a),
        (yard, &b),
        (yard, &dock),
    ] {
        by_hand_mention(&map, memory, thing, 1)?;
    }
    by_hand_mention(&map, again, &a, 0)?;
    Ok(Seed {
        map,
        old,
        again,
        deny,
        yard,
    })
}

fn retire_args(union: &str, phrase: &str) -> String {
    format!("{union} | {phrase}")
}

// the live cables of the union, whichever memory said them, whatever their state, are retired in the name of who calls, and each
// notes the memory of the order and the phrase; what is of another union, kind, direction or of a paper stays.
#[test]
fn a_phrase_retires_the_cables_of_the_union_that_any_memory_said() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let out = map.wired("bo", s.deny, &["--retire", &retire_args(UNION, DENIAL)])?;
    assert_eq!(first_line(&out), counts(s.deny, 0, 5));
    assert_eq!(lines(&out, "  retired ").len(), 5, "{out:?}");
    for (state, memory, agent) in [
        ("done", s.old, "ana"),
        ("trial", s.old, "tia"),
        ("done", s.again, "bo"),
        ("done", s.deny, "bo"),
        ("done", s.yard, "bo"),
    ] {
        let line = format!(
            "  retired {UNION} | {state} | {} | declared by {agent} | from #{memory}",
            map.day(memory)?
        );
        assert!(has_whole_line(&out, &line), "{line}: {out:?}");
    }
    assert_eq!(retired(map)?, "1,2,5,8,9");
    assert_eq!(alive(map)?, "3,4,6,7,10");
    assert_eq!(
        map.text(&format!("SELECT count(*) FROM cable WHERE id IN (1, 2, 5, 8, 9) AND retired_from = {} AND retired_phrase = '{DENIAL}' AND retired_phrase2 IS NULL AND retired_by = 'bo' AND retired_at IS NOT NULL", s.deny))?,
        "5"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM cable WHERE id IN (3, 4, 6, 7, 10) AND retired_from IS NULL AND retired_phrase IS NULL AND retired_at IS NULL")?,
        "5"
    );
    Ok(())
}

// the mention that a cable held is retired in the memory of that cable, and only when no live cable of that memory touches the
// thing and the mention was not said by hand; the line says the memory after a bar when it is not the memory of the order.
#[test]
fn the_mention_of_each_origin_is_retired_when_no_other_cable_of_it_holds_the_thing() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let out = map.wired("bo", s.deny, &["--retire", &retire_args(UNION, DENIAL)])?;
    assert_eq!(lines(&out, "  mention retired ").len(), 4, "{out:?}");
    for line in [
        "  mention retired Alpha Unit".to_owned(),
        "  mention retired Beta Unit".to_owned(),
        format!("  mention retired Beta Unit | #{}", s.again),
        format!("  mention retired Beta Unit | #{}", s.yard),
    ] {
        assert!(has_whole_line(&out, &line), "{line}: {out:?}");
    }
    let alive_mention = |memory: i64, plain: &str| -> Result<String, Box<dyn std::error::Error>> {
        map.text(&format!(
            "SELECT count(*) FROM mention WHERE memory = {memory} AND retired_at IS NULL AND thing = (SELECT id FROM thing WHERE plain = '{plain}')"
        ))
    };
    assert_eq!(alive_mention(s.old, "alpha unit")?, "1");
    assert_eq!(alive_mention(s.old, "beta unit")?, "1");
    assert_eq!(alive_mention(s.old, "gamma unit")?, "1");
    assert_eq!(alive_mention(s.again, "alpha unit")?, "1");
    assert_eq!(alive_mention(s.again, "beta unit")?, "0");
    assert_eq!(alive_mention(s.deny, "alpha unit")?, "0");
    assert_eq!(alive_mention(s.deny, "beta unit")?, "0");
    assert_eq!(alive_mention(s.yard, "alpha unit")?, "1");
    assert_eq!(alive_mention(s.yard, "beta unit")?, "0");
    assert_eq!(alive_mention(s.yard, "dock crane")?, "1");
    assert_eq!(
        map.text(
            "SELECT count(*) FROM mention WHERE retired_at IS NOT NULL AND retired_by = 'bo'"
        )?,
        "4"
    );
    Ok(())
}

// the mentions are cleaned last: one that a new cable of the same order touches is not retired and does not show.
#[test]
fn a_mention_that_a_new_cable_of_the_order_touches_is_not_retired() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let out = map.wired(
        "bo",
        s.deny,
        &[
            "--retire",
            &retire_args(UNION, DENIAL),
            "--cable",
            "Beta Unit | uses | Gamma Unit | done | Beta Unit feeds Gamma Unit still.",
        ],
    )?;
    assert_eq!(first_line(&out), counts(s.deny, 1, 5));
    assert!(
        has_whole_line(&out, "  mention retired Alpha Unit"),
        "{out:?}"
    );
    assert!(
        !has_whole_line(&out, "  mention retired Beta Unit"),
        "{out:?}"
    );
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM mention WHERE memory = {} AND retired_at IS NULL",
            s.deny
        ))?,
        "2"
    );
    Ok(())
}

// a phrase with a bar that is in the memory as it is, one that starts like a state, and two phrases that name one side each are
// all read as the cables read them.
#[test]
fn the_phrase_of_a_retirement_is_read_as_the_phrase_of_a_cable() -> TestResult {
    let map = Map::new()?;
    map.hand_things(
        "machine",
        &[
            ("app", "Rig Unit"),
            ("app", "Lathe Unit"),
            ("app", "Press Unit"),
            ("app", "Crane Unit"),
            ("app", "Hex Unit"),
            ("app", "Ivy Unit"),
        ],
    )?;
    let id = |plain: &str| map.thing("app", plain, "machine");
    let (rig, lathe) = (id("rig unit")?, id("lathe unit")?);
    let (press, crane) = (id("press unit")?, id("crane unit")?);
    let (hex, ivy) = (id("hex unit")?, id("ivy unit")?);
    let said = map.say("bo", "app", "Old notes", "Rig and others")?;
    map.hand_cable((&rig, "works_with", &lathe, "done"), said, "bo")?;
    map.hand_cable((&crane, "uses", &press, "done"), said, "bo")?;
    map.hand_cable((&hex, "uses", &ivy, "done"), said, "bo")?;
    let pipe = map.say(
        "bo",
        "app",
        "Pipe note",
        "Rig Unit | Lathe Unit are no longer joined, says the foreman",
    )?;
    let one = map.wired(
        "bo",
        pipe,
        &[
            "--retire",
            "Rig Unit | works_with | Lathe Unit | Rig Unit | Lathe Unit are no longer joined",
        ],
    )?;
    assert_eq!(first_line(&one), counts(pipe, 0, 1));
    let kept = |memory: i64| {
        map.text(&format!(
            "SELECT retired_from || '~' || retired_phrase || '~' || ifnull(retired_phrase2, 'NULL') FROM cable WHERE memory = {memory} AND retired_at IS NOT NULL AND id = 1"
        ))
    };
    assert_eq!(
        kept(said)?,
        format!("{pipe}~Rig Unit | Lathe Unit are no longer joined~NULL")
    );
    let split = map.say(
        "bo",
        "app",
        "Split note",
        "Press Unit overheats at noon. Crane Unit lifts nothing now.",
    )?;
    let two = map.wired(
        "bo",
        split,
        &[
            "--retire",
            "Crane Unit | uses | Press Unit | Crane Unit lifts nothing now. | Press Unit overheats at noon.",
        ],
    )?;
    assert_eq!(first_line(&two), counts(split, 0, 1));
    assert_eq!(
        map.text(&format!("SELECT retired_phrase || '~' || retired_phrase2 FROM cable WHERE id = 2 AND retired_from = {split}"))?,
        "Crane Unit lifts nothing now.~Press Unit overheats at noon."
    );
    let dusty = map.say(
        "bo",
        "app",
        "Hex denial",
        "done and dusted: Hex Unit no longer feeds Ivy Unit",
    )?;
    let state = map.wired(
        "bo",
        dusty,
        &[
            "--retire",
            "Hex Unit | uses | Ivy Unit | done and dusted: Hex Unit no longer feeds Ivy Unit",
        ],
    )?;
    assert_eq!(first_line(&state), counts(dusty, 0, 1));
    Ok(())
}

// what a retirement does not take: a state as the fourth part (it takes none), a fourth part that is empty and fewer than three
// parts are badly written, before the memory is looked at.
#[test]
fn a_retirement_takes_no_state_and_an_empty_phrase_is_badly_written() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    for union in [
        format!("{UNION} | done"),
        format!("{UNION} | trial | {DENIAL}"),
        format!("{UNION} |  decided  | {DENIAL}"),
        format!("{UNION} |"),
        format!("{UNION} |   "),
        "Alpha Unit | uses".to_owned(),
    ] {
        let out = map.bad_retire("bo", s.deny, &union, 2)?;
        assert!(!out.stderr.is_empty(), "{union:?}: {out:?}");
        map.bad_retire("bo", 99_999, &union, 2)?;
    }
    let state = map.bad_retire("bo", s.deny, &format!("{UNION} | done"), 2)?;
    assert!(state.stderr.contains("takes no state"), "{state:?}");
    Ok(())
}

// a phrase that is not in the memory is refused naming it, and a phrase that does not name both sides names the one that is
// missing and gives the two ways out; nothing is written.
#[test]
fn the_phrase_has_to_be_in_the_memory_and_name_both_sides() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let absent = map.bad_retire("bo", s.deny, &retire_args(UNION, "Alpha Unit is gone"), 1)?;
    assert!(
        absent.stderr.contains("Alpha Unit is gone")
            && absent
                .stderr
                .contains(&format!("is not in memory #{}", s.deny)),
        "{absent:?}"
    );
    let one_side = map.bad_retire(
        "bo",
        s.deny,
        &retire_args("Alpha Unit | uses | Gamma Unit", DENIAL),
        1,
    )?;
    assert!(
        one_side.stderr.contains("Gamma Unit") && one_side.stderr.contains("--alias"),
        "{one_side:?}"
    );
    assert!(one_side.stderr.contains("second phrase"), "{one_side:?}");
    assert_eq!(alive(map)?, "1,2,3,4,5,6,7,8,9,10");
    Ok(())
}

// with no live cable that a memory can retire the refusal names the union; with a phrase it says that no memory can retire it and
// speaks of a paper and of the owner only when the union has a live paper cable; with no phrase it says the way with a phrase.
#[test]
fn a_union_with_nothing_to_retire_is_refused_with_its_way() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let none = map.bad_retire(
        "bo",
        s.deny,
        &retire_args("Alpha Unit | marks | Beta Unit", DENIAL),
        1,
    )?;
    assert!(
        none.stderr.contains("Alpha Unit") && none.stderr.contains("Beta Unit"),
        "{none:?}"
    );
    assert!(
        none.stderr.contains("no live cable") && none.stderr.contains("a memory can retire"),
        "{none:?}"
    );
    assert!(
        !none.stderr.contains("paper") && !none.stderr.contains("owner"),
        "{none:?}"
    );
    let a = map.thing("app", "alpha unit", "machine")?;
    let b = map.thing("app", "beta unit", "machine")?;
    map.hand(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES ({a}, 'marks', {b}, 'decided', 'plan.md', 'a phrase of the paper', '2026-06-10', 'pat')"
    ))?;
    let paper = map.bad_retire(
        "bo",
        s.deny,
        &retire_args("Alpha Unit | marks | Beta Unit", DENIAL),
        1,
    )?;
    assert!(
        paper.stderr.contains("paper") && paper.stderr.contains("owner"),
        "{paper:?}"
    );
    let bare = map.bad_retire("bo", s.deny, "Alpha Unit | marks | Beta Unit", 1)?;
    assert!(
        bare.stderr
            .contains("--retire \"<from> | <cable kind> | <to> | <phrase>\""),
        "{bare:?}"
    );
    assert!(!bare.stderr.contains("owner"), "{bare:?}");
    assert_eq!(
        map.text("SELECT count(*) FROM cable WHERE paper = 'plan.md' AND retired_at IS NULL")?,
        "2"
    );
    Ok(())
}

// a worker does not retire; an agent tied to a drawer retires only cables of memories of its drawers and does not see the rest in
// the answer; and a cable of another kind, of another direction or of a paper is never touched.
#[test]
fn a_tied_agent_retires_only_what_its_drawers_hold() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let worker = map.bad_retire("wil", s.deny, &retire_args(UNION, DENIAL), 1)?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let out = map.wired("tia", s.deny, &["--retire", &retire_args(UNION, DENIAL)])?;
    assert_eq!(first_line(&out), counts(s.deny, 0, 4));
    assert_eq!(retired(map)?, "1,2,5,8");
    assert!(!out.stdout.contains(&format!("#{}", s.yard)), "{out:?}");
    assert!(!out.stdout.contains("yard"), "{out:?}");
    assert_eq!(alive(map)?, "3,4,6,7,9,10");
    Ok(())
}

// the personal drawer does not cross in either way: from a personal memory no cable of another memory is retired, and a cable of
// a personal memory is not retired from a memory that is not personal.
#[test]
fn the_personal_drawer_does_not_cross_when_retiring() -> TestResult {
    let s = seed()?;
    let map = &s.map;
    let denial = map.say("ana", "personal", "Private denial", DENIAL)?;
    let across = map.rejected("ana", denial, &["--retire", &retire_args(UNION, DENIAL)], 1)?;
    assert!(!across.stderr.is_empty(), "{across:?}");
    assert_eq!(alive(map)?, "1,2,3,4,5,6,7,8,9,10");
    map.hand_thing("personal", "Vault Door", "machine", "ana")?;
    map.hand_thing("personal", "Safe Box", "machine", "ana")?;
    let vault = map.thing("personal", "vault door", "machine")?;
    let safe = map.thing("personal", "safe box", "machine")?;
    let own = map.say(
        "ana",
        "personal",
        "Private line",
        "Vault Door guards Safe Box",
    )?;
    map.hand_cable((&vault, "uses", &safe, "done"), own, "ana")?;
    let again = map.say(
        "ana",
        "personal",
        "Private denial again",
        "Vault Door no longer guards Safe Box",
    )?;
    let from_app = map.say(
        "ana",
        "app",
        "Public denial",
        "Vault Door no longer guards Safe Box",
    )?;
    map.rejected(
        "ana",
        from_app,
        &[
            "--retire",
            "Vault Door | uses | Safe Box | Vault Door no longer guards Safe Box",
        ],
        1,
    )?;
    let inside = map.wired(
        "ana",
        again,
        &[
            "--retire",
            "Vault Door | uses | Safe Box | Vault Door no longer guards Safe Box",
        ],
    )?;
    assert_eq!(first_line(&inside), counts(again, 0, 1));
    assert_eq!(
        map.text(&format!(
            "SELECT retired_from FROM cable WHERE memory = {own}"
        ))?,
        again.to_string()
    );
    Ok(())
}

const SHARED: &str = "Shared Unit | uses | Other Unit | Shared Unit no longer feeds Other Unit";

// a house with two things of home, which a personal memory and one of work both see, a cable of a memory of work and a cable of a
// personal memory on them.
fn home_house() -> Result<(Map, i64, i64), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing(&home, "Shared Unit", "machine", "bo")?;
    map.hand_thing(&home, "Other Unit", "machine", "bo")?;
    let shared = map.thing(&home, "shared unit", "machine")?;
    let other = map.thing(&home, "other unit", "machine")?;
    let work = map.say("bo", "app", "Work line", "Shared Unit feeds Other Unit")?;
    let private = map.say(
        "ana",
        "personal",
        "Private line",
        "Shared Unit feeds Other Unit",
    )?;
    map.hand_cable((&shared, "uses", &other, "done"), work, "bo")?;
    map.hand_cable((&shared, "uses", &other, "trial"), private, "ana")?;
    let work_denial = map.say(
        "bo",
        "app",
        "Work denial",
        "Shared Unit no longer feeds Other Unit",
    )?;
    let private_denial = map.say(
        "ana",
        "personal",
        "Private denial",
        "Shared Unit no longer feeds Other Unit",
    )?;
    Ok((map, work_denial, private_denial))
}

// from a personal memory a cable that a memory of work said on two things of home is not retired: only the personal one is.
#[test]
fn a_personal_memory_does_not_retire_a_cable_of_work_on_the_things_of_home() -> TestResult {
    let (map, _, private_denial) = home_house()?;
    let out = map.wired("ana", private_denial, &["--retire", SHARED])?;
    assert_eq!(first_line(&out), counts(private_denial, 0, 1));
    assert_eq!(alive(&map)?, "1");
    Ok(())
}

// from a memory of work a cable of a personal memory on two things of home is not retired: only the one of work is.
#[test]
fn a_memory_of_work_does_not_retire_a_cable_of_a_personal_memory_on_the_things_of_home()
-> TestResult {
    let (map, work_denial, _) = home_house()?;
    let out = map.wired("bo", work_denial, &["--retire", SHARED])?;
    assert_eq!(first_line(&out), counts(work_denial, 0, 1));
    assert_eq!(alive(&map)?, "2");
    Ok(())
}
