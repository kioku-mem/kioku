//! A cable or a retirement that is badly written is code 2, before the memory is looked at and with nothing written, and the answer
//! says how it is written; a kind or a state that is not in the list is answered with the list.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::Map;

const GOOD: &str = "Alpha Unit | uses | Beta Unit | done | Alpha Unit feeds Beta Unit";

// a cable has five parts and none of them is empty; with fewer, or with an empty one, it is badly written, and the answer shows
// the shape. The memory does not even need to exist.
#[test]
fn a_cable_has_five_parts_and_none_is_empty() -> TestResult {
    let map = Map::new()?;
    let memory = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit")?;
    for cable in [
        "",
        "Alpha Unit",
        "Alpha Unit | uses | Beta Unit",
        "Alpha Unit | uses | Beta Unit | done",
        "| uses | Beta Unit | done | Alpha Unit feeds Beta Unit",
        "Alpha Unit | | Beta Unit | done | Alpha Unit feeds Beta Unit",
        "Alpha Unit | uses | | done | Alpha Unit feeds Beta Unit",
        "Alpha Unit | uses | Beta Unit | | Alpha Unit feeds Beta Unit",
        "Alpha Unit | uses | Beta Unit | done |",
        "Alpha Unit | uses | Beta Unit | done |    ",
        "|||||",
    ] {
        let out = map.bad_cable("bo", memory, cable, 2)?;
        assert!(
            out.stderr
                .contains("<from> | <cable kind> | <to> | <state> | <phrase>"),
            "{cable:?}: {out:?}"
        );
        let missing = map.bad_cable("bo", 99_999, cable, 2)?;
        assert!(
            missing.stderr.contains("five parts"),
            "{cable:?}: {missing:?}"
        );
    }
    Ok(())
}

// a kind that is not in the list, or a state, is answered with what the list holds; the kinds and the states are written as they
// are, capitals included.
#[test]
fn a_kind_or_a_state_outside_the_list_is_answered_with_the_list() -> TestResult {
    let map = Map::new()?;
    let memory = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit")?;
    for kind in ["eats", "Uses", "part-of", "feeds"] {
        let out = map.bad_cable(
            "bo",
            memory,
            &format!("Alpha Unit | {kind} | Beta Unit | done | Alpha Unit feeds Beta Unit"),
            2,
        )?;
        assert!(out.stderr.contains(kind), "{kind}: {out:?}");
        for valid in ["uses", "produces", "marks", "leads_to"] {
            assert!(out.stderr.contains(valid), "{kind}: {valid}: {out:?}");
        }
    }
    for state in ["ready", "Done", "ongoing", "idea"] {
        let out = map.bad_cable(
            "bo",
            memory,
            &format!("Alpha Unit | uses | Beta Unit | {state} | Alpha Unit feeds Beta Unit"),
            2,
        )?;
        assert!(out.stderr.contains(state), "{state}: {out:?}");
        for valid in ["done", "decided", "trial"] {
            assert!(out.stderr.contains(valid), "{state}: {valid}: {out:?}");
        }
    }
    let retire = map.bad_retire("bo", memory, "Alpha Unit | eats | Beta Unit", 2)?;
    assert!(
        retire.stderr.contains("eats") && retire.stderr.contains("uses"),
        "{retire:?}"
    );
    Ok(())
}

// a retirement has three parts and may have a phrase after them: with fewer than three, with an empty phrase, with a state as the
// fourth part or with an empty one of the three, it is badly written, and the answer says what a retirement takes.
#[test]
fn a_retirement_has_three_parts_and_may_have_a_phrase() -> TestResult {
    let map = Map::new()?;
    let memory = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit")?;
    for union in [
        "",
        "Alpha Unit",
        "Alpha Unit | uses",
        "Alpha Unit | uses | Beta Unit |",
        "Alpha Unit | uses | Beta Unit |   ",
        "Alpha Unit | uses | Beta Unit | done",
        "Alpha Unit | uses | Beta Unit | trial | Alpha Unit feeds no more",
        "| uses | Beta Unit",
        "Alpha Unit | | Beta Unit",
        "Alpha Unit | uses |",
    ] {
        let out = map.bad_retire("bo", memory, union, 2)?;
        assert!(out.stderr.contains("three parts"), "{union:?}: {out:?}");
        assert!(out.stderr.contains("takes no state"), "{union:?}: {out:?}");
        map.bad_retire("bo", 99_999, union, 2)?;
    }
    Ok(())
}

// a side is read like a thing named with --thing: with an empty kind, a kind that is not in the list or a control byte, it is
// badly written.
#[test]
fn a_side_that_cannot_be_read_is_badly_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit")?;
    for side in ["Alpha Unit:", "Alpha Unit:gadget", "Alpha\u{7}Unit"] {
        let cable = format!("{side} | uses | Beta Unit | done | Alpha Unit feeds Beta Unit");
        map.bad_cable("bo", memory, &cable, 2)?;
        map.bad_retire("bo", memory, &format!("{side} | uses | Beta Unit"), 2)?;
    }
    Ok(())
}

// an order that says nothing, an option with no value and a bad alias are badly written, and a cable that is badly written is
// code 2 for a worker and for a caller that is not known too: what is written wrong is told before who writes it.
#[test]
fn an_empty_order_and_a_missing_value_are_badly_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit")?;
    let none = map.refused("bo", memory, &[], 2)?;
    assert!(none.stderr.contains("nothing to say"), "{none:?}");
    map.refused("bo", memory, &["--cable"], 2)?;
    map.refused("bo", memory, &["--retire"], 2)?;
    map.refused("bo", memory, &["--alias", "Kiln"], 2)?;
    for agent in ["wil", "zed"] {
        map.bad_cable(agent, memory, "Alpha Unit | uses | Beta Unit | done", 2)?;
    }
    let good = map.refused("wil", memory, &["--cable", GOOD], 1)?;
    assert!(good.stderr.contains("kioku jot"), "{good:?}");
    Ok(())
}

// a control character at the edge of a part of a cable or of a retirement, or beside a bar, is badly written: the edges are looked at
// before the spaces are cut. Plain spaces at the edges are still cut. The phrase is not a part of this rule.
#[test]
fn a_control_character_at_the_edge_of_a_part_is_badly_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit")?;
    map.hand_things("machine", &[("app", "Alpha Unit"), ("app", "Beta Unit")])?;
    let cable_parts = ["Alpha Unit", "uses", "Beta Unit", "done"];
    for control in ['\t', '\n', '\r', '\u{b}', '\u{c}', '\u{85}'] {
        for at in 0..4 {
            for before in [true, false] {
                let mut parts = cable_parts.map(str::to_owned);
                if let Some(part) = parts.get_mut(at) {
                    *part = if before {
                        format!("{control}{part}")
                    } else {
                        format!("{part}{control}")
                    };
                }
                let cable = format!(
                    "{} | {} | {} | {} | Alpha Unit feeds Beta Unit",
                    parts[0], parts[1], parts[2], parts[3]
                );
                map.bad_cable("bo", memory, &cable, 2)?;
                if at < 3 {
                    let union = format!("{} | {} | {}", parts[0], parts[1], parts[2]);
                    map.bad_retire("bo", memory, &union, 2)?;
                }
            }
        }
    }
    let spaced = "   Alpha Unit   |  uses |   Beta Unit  |  done  | Alpha Unit feeds Beta Unit";
    map.cabled("bo", memory, &[spaced])?;
    assert_eq!(map.live(memory)?, "1");
    let phrase = "Alpha Unit | marks | Beta Unit | done | Alpha Unit feeds\nBeta Unit";
    let refused = map.bad_cable("bo", memory, phrase, 1)?;
    assert!(refused.stderr.contains("is not in memory"), "{refused:?}");
    Ok(())
}
