//! The most letters of the phrase of a retirement: each phrase has at most 2000 letters, counted in letters and not in bytes; a
//! longer one is badly written once the memory exists and the phrase is in it, before anything else is looked at.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::first_line;
use harness::TestResult;
use wiring::Map;

const UNION: &str = "Alpha Unit | uses | Beta Unit";

// a house with the two things, a memory that said the cable and a memory with this text.
fn house(text: &str) -> Result<(Map, i64), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    map.hand_things("machine", &[("app", "Alpha Unit"), ("app", "Beta Unit")])?;
    let a = map.thing("app", "alpha unit", "machine")?;
    let b = map.thing("app", "beta unit", "machine")?;
    let old = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit")?;
    map.hand_cable((&a, "uses", &b, "done"), old, "bo")?;
    let deny = map.say("bo", "app", "Line denied", text)?;
    Ok((map, deny))
}

// a text with the two names and filler that makes it exactly `letters` letters long.
fn text_of(letters: usize, filler: char) -> String {
    let mut text = String::from("Alpha Unit no longer feeds Beta Unit ");
    while text.chars().count() < letters {
        text.push(filler);
    }
    text
}

fn counts(memory: i64) -> String {
    format!("wired #{memory} | things 0 | cables 0 | retired 1 | aliases 0")
}

// a phrase of exactly 2000 letters is good, also when its letters are two bytes long; one letter more is badly written and names
// the phrase and the number.
#[test]
fn a_phrase_of_two_thousand_letters_is_good_and_one_more_is_not() -> TestResult {
    for filler in ['x', '\u{e9}'] {
        let exact = text_of(2000, filler);
        let (map, deny) = house(&exact)?;
        let phrase = format!("{UNION} | {exact}");
        let out = map.wired("bo", deny, &["--retire", &phrase])?;
        assert_eq!(first_line(&out), counts(deny));
        let long = text_of(2001, filler);
        let (map, deny) = house(&long)?;
        let phrase = format!("{UNION} | {long}");
        let bad = map.rejected("bo", deny, &["--retire", &phrase], 2)?;
        assert!(
            bad.stderr.contains("phrase") && bad.stderr.contains("2000"),
            "{bad:?}"
        );
        assert!(!bad.stderr.contains("second phrase"), "{bad:?}");
    }
    Ok(())
}

// two phrases of 1200 letters are good (2400 together); a second phrase of 2001 letters is badly written as the second phrase.
#[test]
fn each_of_the_two_phrases_has_its_own_cap() -> TestResult {
    let first = format!("Alpha Unit no longer feeds {}", "a".repeat(1180));
    let second = format!("Beta Unit is idle {}", "b".repeat(1190));
    let (map, deny) = house(&format!("{first}. {second}"))?;
    let both = format!("{UNION} | {first} | {second}");
    let out = map.wired("bo", deny, &["--retire", &both])?;
    assert_eq!(first_line(&out), counts(deny));

    let long = format!("Beta Unit is idle {}", "c".repeat(2001));
    let (map, deny) = house(&format!("{first}. {long}"))?;
    let too_long = format!("{UNION} | {first} | {long}");
    let bad = map.rejected("bo", deny, &["--retire", &too_long], 2)?;
    assert!(
        bad.stderr.contains("second phrase") && bad.stderr.contains("2000"),
        "{bad:?}"
    );
    Ok(())
}

// a long phrase that is not literal in the memory is refused as not literal, and a memory that does not exist is said first.
#[test]
fn a_long_phrase_that_is_not_in_the_memory_is_refused_for_that() -> TestResult {
    let (map, deny) = house("Alpha Unit no longer feeds Beta Unit")?;
    let long = text_of(2500, 'z');
    let phrase = format!("{UNION} | {long}");
    let out = map.rejected("bo", deny, &["--retire", &phrase], 1)?;
    assert!(out.stderr.contains("is not in memory"), "{out:?}");
    let missing = map.rejected("bo", 99_999, &["--retire", &phrase], 1)?;
    assert!(missing.stderr.contains("no memory #99999"), "{missing:?}");
    Ok(())
}
