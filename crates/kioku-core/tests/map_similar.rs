//! The count of trigrams between two plain names: the value of the trigram similarity of a database, written by hand, and the two
//! floors that are measured with whole numbers.

use kioku_core::{Overlap, more_alike, overlap, plain, shown_when_missing, stops_creation};
use std::cmp::Ordering;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

/// A row of the reference table: first name, second name and value.
type Row = (String, String, f64);

/// The rows of the reference table whose two names are already their own plain form: first name, second name and value.
fn rows() -> Result<Vec<Row>, Box<dyn Error>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("trigram-pairs.tsv");
    let mut rows = Vec::new();
    for line in std::fs::read_to_string(path)?.lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let (Some(first), Some(second), Some(value)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(format!("a row without three columns: {line:?}").into());
        };
        rows.push((first.to_owned(), second.to_owned(), value.parse()?));
    }
    Ok(rows)
}

fn counted(first: &str, second: &str) -> (usize, usize) {
    let both = overlap(first, second);
    (both.common, both.union)
}

// the count alone, with no plain form in front of it, gives the value that the reference table measured, in every row.
#[test]
fn the_count_gives_the_value_of_the_reference_table() -> TestResult {
    let rows = rows()?;
    assert_eq!(rows.len(), 4656);
    for (first, second, value) in &rows {
        let both = overlap(first, second);
        let ratio = if both.union == 0 {
            0.0
        } else {
            f64::from(u32::try_from(both.common)?) / f64::from(u32::try_from(both.union)?)
        };
        assert!(
            (ratio - value).abs() <= 1e-6,
            "{first:?} and {second:?}: {} of {} is {ratio} and the table says {value}",
            both.common,
            both.union
        );
    }
    Ok(())
}

// the names of the table are their own plain form, so that the count alone is the count of what the program compares.
#[test]
fn the_names_of_the_table_are_already_plain() -> TestResult {
    for (first, second, _) in rows()? {
        assert_eq!(plain(&first), first);
        assert_eq!(plain(&second), second);
    }
    Ok(())
}

// the word is padded with two spaces before and one after, a trigram that repeats counts once, and what is not a letter or a
// digit splits words and is not counted.
#[test]
fn a_name_is_the_set_of_the_trigrams_of_its_padded_words() {
    assert_eq!(counted("a", "a"), (2, 2));
    assert_eq!(counted("a", "a a"), (2, 2));
    assert_eq!(counted("kiln", "kiln 2"), (5, 7));
    assert_eq!(counted("a-b", "a b"), (4, 4));
    assert_eq!(counted("a_b", "a/b"), (4, 4));
    assert_eq!(counted("a.b", "a b"), (4, 4));
    assert_eq!(counted("ab12", "ab 12"), (3, 8));
    assert_eq!(counted("aaaa", "aaa"), (4, 4));
}

// the letters and digits of any script make words and trigrams as they are, counted as characters and not as bytes.
#[test]
fn trigrams_are_characters_of_any_script() {
    let first = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}";
    let second = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440}";
    let (common, union) = counted(first, second);
    assert_eq!((common, union), (7, 11));
    assert_eq!(counted("\u{ac00}", "\u{ac00} \u{ac00}"), (2, 2));
}

// 9 of 20 trigrams is exactly the floor of the creation, and 1 of 5 is exactly the floor of what is shown when a name is missing.
#[test]
fn the_floors_are_exact_with_whole_numbers() {
    let nine = overlap("kompdlsksfs", "kovpdlsksfs trve");
    assert_eq!((nine.common, nine.union), (9, 20));
    assert!(stops_creation(nine));
    assert!(shown_when_missing(nine));
    let eight = overlap("anchor lamp", "anchor ledger");
    assert_eq!((eight.common, eight.union), (8, 18));
    assert!(!stops_creation(eight));
    assert!(shown_when_missing(eight));
    let fifth = overlap("a", "abc");
    assert_eq!((fifth.common, fifth.union), (1, 5));
    assert!(!stops_creation(fifth));
    assert!(shown_when_missing(fifth));
    let less = overlap("a", "abcd");
    assert_eq!((less.common, less.union), (1, 6));
    assert!(!shown_when_missing(less));
    assert!(!stops_creation(Overlap {
        common: 44,
        union: 100
    }));
    assert!(stops_creation(Overlap {
        common: 45,
        union: 100
    }));
    assert!(!shown_when_missing(Overlap {
        common: 19,
        union: 100
    }));
    assert!(shown_when_missing(Overlap {
        common: 20,
        union: 100
    }));
}

// a name with no letters or digits has no trigrams: it is like nothing, not even like another one with none, and no floor is reached
// when the union is zero.
#[test]
fn a_name_with_no_trigrams_is_like_nothing() {
    for (first, second) in [
        ("///", "..."),
        ("abc xyz", "..."),
        ("///", "abc xyz"),
        ("", ""),
    ] {
        let both = overlap(first, second);
        assert!(!stops_creation(both), "{first:?} {second:?}");
        assert!(!shown_when_missing(both), "{first:?} {second:?}");
    }
    let empty = overlap("///", "...");
    assert_eq!((empty.common, empty.union), (0, 0));
    assert!(!stops_creation(Overlap {
        common: 0,
        union: 0
    }));
    assert!(!shown_when_missing(Overlap {
        common: 0,
        union: 0
    }));
}

// the count takes plain forms: with the plain form in front, capitals and accents do not count; and without it a capital is another
// character, which is why whoever uses the count passes the plain form.
#[test]
fn the_plain_form_in_front_makes_capitals_and_accents_not_count() {
    let names = [
        ("Caf\u{e9} Bar", "Cafe Bar Crew"),
        ("Cr\u{e8}me Br\u{fb}l\u{e9}e", "Creme Brulee Bar"),
        ("\u{d1}and\u{fa} El\u{e9}ctrico", "Nandu Electrico Kit"),
    ];
    for (first, second) in names {
        assert!(
            stops_creation(overlap(&plain(first), &plain(second))),
            "{first:?} {second:?}"
        );
    }
    let (common, union) = counted("Cafe Bar", "cafe bar");
    assert!(common < union);
}

fn count(common: usize, union: usize) -> Overlap {
    Overlap { common, union }
}

// a count with no trigrams in it (union zero) is worth less than any count with something in common, and the same as any count
// with nothing in common, whichever side it is on.
#[test]
fn a_count_with_no_trigrams_is_worth_less_than_one_in_common() {
    let none = count(0, 0);
    for some in [count(1, 5), count(6, 8), count(1, 20), count(8, 8)] {
        assert_eq!(more_alike(some, none), Ordering::Greater, "{some:?}");
        assert_eq!(more_alike(none, some), Ordering::Less, "{some:?}");
    }
    for nothing in [count(0, 0), count(0, 7)] {
        assert_eq!(more_alike(nothing, none), Ordering::Equal, "{nothing:?}");
        assert_eq!(more_alike(none, nothing), Ordering::Equal, "{nothing:?}");
    }
}

// comparing two counts is an order: what is more than another is less the other way, and more than more is more.
#[test]
fn comparing_two_counts_is_an_order() {
    let counts = [
        count(0, 0),
        count(0, 7),
        count(1, 5),
        count(2, 10),
        count(6, 8),
        count(3, 4),
        count(8, 8),
        count(1, 20),
    ];
    for first in counts {
        for second in counts {
            assert_eq!(
                more_alike(first, second),
                more_alike(second, first).reverse(),
                "{first:?} {second:?}"
            );
            for third in counts {
                if more_alike(first, second) != Ordering::Less
                    && more_alike(second, third) != Ordering::Less
                {
                    assert_ne!(
                        more_alike(first, third),
                        Ordering::Less,
                        "{first:?} {second:?} {third:?}"
                    );
                }
                if more_alike(first, second) == Ordering::Greater
                    && more_alike(second, third) == Ordering::Greater
                {
                    assert_eq!(
                        more_alike(first, third),
                        Ordering::Greater,
                        "{first:?} {second:?} {third:?}"
                    );
                }
            }
        }
    }
}
