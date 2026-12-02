//! The lines that `kioku admin thing merge` and `move` list when several things have the name that was written: a line that can be
//! typed names that thing and no other when it is typed as it is. A thing with no kind whose name has a colon inside has no such line
//! (typed, it would be read as `<name>:<kind>`), and the answer says why; a thing with a kind and a colon in its name keeps its line.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::{Out, TestResult};
use joining::listed;
use seeing::{Seeing, words_of};

const WHY: &str = "(no kind, drawer ";
const COLON: &str = "the name has a colon, which is read as the start of a kind";

/// The listed lines of an answer, each one as the words that a terminal would give.
fn typed_words(out: &Out) -> Vec<Vec<String>> {
    listed(out).iter().map(|line| words_of(line)).collect()
}

// merge: two things with no kind and a colon inside the same name, each alone in its drawer: no line to type, a line that says why.
#[test]
fn merge_gives_no_line_to_type_for_a_name_with_a_colon_and_no_kind() -> TestResult {
    let house = Seeing::new()?;
    let first = house.thing("app", "p:q", "p:q", "", "bo")?;
    let second = house.thing("yard", "p:q", "p:q", "", "bo")?;
    house.alias(&first, "pq", "pq", None)?;
    house.alias(&second, "pq", "pq", None)?;
    house.thing("app", "Target", "target", "machine", "bo")?;
    let out = house.refused(&["merge", "pq", "--into", "Target"], 1)?;
    let lines = listed(&out);
    assert_eq!(lines.len(), 2, "{out:?}");
    for (line, drawer) in lines.iter().zip(["app", "yard"]) {
        assert!(
            line.starts_with(&format!("p:q {WHY}{drawer}): ")) && line.contains(COLON),
            "{line}: {out:?}"
        );
    }
    Ok(())
}

// move: a thing with no kind and a colon inside and another with the same name and a kind, both reached by an alias: the one with no kind
// says why (the colon comes first), the other has its line, and typing that line moves that thing and no other.
#[test]
fn move_gives_no_line_to_type_for_a_name_with_a_colon_and_no_kind() -> TestResult {
    let house = Seeing::new()?;
    let bare = house.thing("app", "p:q", "p:q", "", "bo")?;
    let pump = house.thing("app", "p:q", "p:q", "machine", "bo")?;
    house.alias(&bare, "pq", "pq", None)?;
    house.alias(&pump, "pq", "pq", None)?;
    let out = house.refused(&["move", "pq", "--from", "app", "--to", "yard"], 1)?;
    let lines = listed(&out);
    assert_eq!(lines.len(), 2, "{out:?}");
    let colon: Vec<&String> = lines.iter().filter(|line| line.contains(WHY)).collect();
    assert_eq!(colon.len(), 1, "{out:?}");
    assert!(colon[0].contains(COLON), "{out:?}");
    let words = typed_words(&out);
    let typed: Vec<&Vec<String>> = words.iter().filter(|w| w.len() == 1).collect();
    assert_eq!(typed, [&vec!["p:q:machine".to_owned()]], "{out:?}");
    house.done(&["move", "p:q:machine", "--from", "app", "--to", "yard"])?;
    assert_eq!(house.drawer_of(&pump)?, "yard");
    assert_eq!(house.drawer_of(&bare)?, "app");
    Ok(())
}

// merge: two things with a kind and the same name with a colon inside, in two drawers: each has its line, and typing a line merges that
// thing and no other.
#[test]
fn merge_lines_of_a_name_with_a_colon_and_a_kind_find_that_thing() -> TestResult {
    let house = Seeing::new()?;
    let machine = house.thing("app", "a:b", "a:b", "machine", "bo")?;
    let data = house.thing("yard", "a:b", "a:b", "data", "bo")?;
    house.alias(&machine, "ab", "ab", None)?;
    house.alias(&data, "ab", "ab", None)?;
    let target = house.thing("app", "Target", "target", "machine", "bo")?;
    let out = house.refused(&["merge", "ab", "--into", "Target"], 1)?;
    let words = typed_words(&out);
    assert_eq!(words.len(), 2, "{out:?}");
    assert!(words.iter().all(|w| w.len() == 1), "{out:?}");
    let first = words.first().and_then(|w| w.first()).ok_or("no line")?;
    house.done(&["merge", first, "--into", "Target"])?;
    let (chosen, other) = if first.contains(":machine") {
        (&machine, &data)
    } else {
        (&data, &machine)
    };
    assert_eq!(house.merged_into(chosen)?, target, "{first}");
    assert_eq!(house.merged_into(other)?, "-", "{first}");
    Ok(())
}

// move: the same with two things of the same drawer that differ by their kind.
#[test]
fn move_lines_of_a_name_with_a_colon_and_a_kind_find_that_thing() -> TestResult {
    let house = Seeing::new()?;
    let machine = house.thing("app", "a:b", "a:b", "machine", "bo")?;
    let data = house.thing("app", "a:b", "a:b", "data", "bo")?;
    house.alias(&machine, "ab", "ab", None)?;
    house.alias(&data, "ab", "ab", None)?;
    let out = house.refused(&["move", "ab", "--from", "app", "--to", "yard"], 1)?;
    let words = typed_words(&out);
    assert_eq!(words.len(), 2, "{out:?}");
    assert!(words.iter().all(|w| w.len() == 1), "{out:?}");
    let first = words.first().and_then(|w| w.first()).ok_or("no line")?;
    house.done(&["move", first, "--from", "app", "--to", "yard"])?;
    let (chosen, other) = if first.ends_with(":machine") {
        (&machine, &data)
    } else {
        (&data, &machine)
    };
    assert_eq!(house.drawer_of(chosen)?, "yard", "{first}");
    assert_eq!(house.drawer_of(other)?, "app", "{first}");
    Ok(())
}
