//! What the database accepts and refuses about the map when a writer skips the program: each case of
//! `fixtures/map_cases.sql` is a few statements written by hand against a copy of the same small house, and the database
//! has to accept them or refuse one of them with the text the case names. The cases are grouped by what they are about.

#[path = "support/house.rs"]
mod house;
#[path = "support/map.rs"]
mod map;

use map::{TestResult, cases, run_group};

// the cases are a hundred and twenty-two, each with its own id, and none is left out of a group.
#[test]
fn every_case_is_listed_once_and_belongs_to_a_group() {
    let all = cases();
    assert_eq!(all.len(), 122);
    let mut ids: Vec<&str> = all.iter().map(|case| case.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 122, "an id is repeated");
    for case in &all {
        assert!(
            ["T", "V", "A", "C", "M", "G", "D"]
                .iter()
                .any(|prefix| case.id.starts_with(prefix)),
            "{}",
            case.id
        );
        assert!(!case.sql.is_empty(), "{} has no statements", case.id);
        assert!(case.accepted == case.needle.is_empty(), "{}", case.id);
    }
}

// a thing: its name and plain form, who makes it, where, and that two of the same name and kind do not fit in a drawer.
#[test]
fn the_cases_about_things_give_what_the_rules_say() -> TestResult {
    run_group("T", 25)
}

// a thing changes drawer only with a row of a move of the owner.
#[test]
fn the_cases_about_moves_give_what_the_rules_say() -> TestResult {
    run_group("V", 11)
}

// an alias: where it comes from, who gives it, what it may be called and that it is not changed.
#[test]
fn the_cases_about_aliases_give_what_the_rules_say() -> TestResult {
    run_group("A", 24)
}

// a cable: its origin, its phrase and day, who declares it, what it joins and how it is retired.
#[test]
fn the_cases_about_cables_give_what_the_rules_say() -> TestResult {
    run_group("C", 37)
}

// a mention: which memory it comes from, who says it and how it is retired and put back.
#[test]
fn the_cases_about_mentions_give_what_the_rules_say() -> TestResult {
    run_group("M", 19)
}

// a merge goes in one way: the thing that goes away is marked first and what points to it moves after.
#[test]
fn the_cases_about_merges_give_what_the_rules_say() -> TestResult {
    run_group("G", 5)
}

// the migration leaves the version of the rule of the plain form.
#[test]
fn the_case_about_the_version_of_the_plain_form_gives_what_the_rules_say() -> TestResult {
    run_group("D", 1)
}
