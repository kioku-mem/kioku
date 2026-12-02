//! How much two names look alike, counted with trigrams as a trigram index of a database counts them. Both names are plain forms:
//! the count does not work out the plain form, whoever uses it passes it already worked out. A name is cut into words (runs of
//! letters and digits of any script), each word is padded with two spaces before and one after, and every run of three
//! characters of a padded word is a trigram. A name is the set of its trigrams, so a trigram that repeats counts once. Two
//! names look alike as much as the trigrams they share over the trigrams that either has; the floors are compared with whole
//! numbers, never with a number with a point.

use std::collections::HashSet;

/// How many trigrams two names share and how many either of them has.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Overlap {
    /// The trigrams that both names have.
    pub common: usize,
    /// The trigrams that at least one of the names has.
    pub union: usize,
}

/// The set of trigrams of a plain name.
fn trigrams(plain: &str) -> HashSet<[char; 3]> {
    let mut set = HashSet::new();
    for word in plain.split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        let padded: Vec<char> = "  "
            .chars()
            .chain(word.chars())
            .chain(" ".chars())
            .collect();
        for window in padded.windows(3) {
            if let [first, second, third] = window {
                set.insert([*first, *second, *third]);
            }
        }
    }
    set
}

/// How many trigrams two plain names share and how many either has. When a name has no trigram (it has no letter or digit) the two
/// numbers are zero, which no floor reaches.
#[must_use]
pub fn overlap(first: &str, second: &str) -> Overlap {
    let (one, other) = (trigrams(first), trigrams(second));
    if one.is_empty() || other.is_empty() {
        return Overlap {
            common: 0,
            union: 0,
        };
    }
    let common = one.intersection(&other).count();
    Overlap {
        common,
        union: one.len().saturating_add(other.len()).saturating_sub(common),
    }
}

/// Whether `common` over `union` reaches `numerator` over `denominator`: only with a union that is not zero.
fn reaches(count: Overlap, numerator: usize, denominator: usize) -> bool {
    count.union > 0
        && count.common.saturating_mul(denominator) >= count.union.saturating_mul(numerator)
}

/// Whether two names look alike enough to stop the creation of a thing: 9 of 20 or more.
#[must_use]
pub fn stops_creation(count: Overlap) -> bool {
    reaches(count, 9, 20)
}

/// Whether two names look alike enough to be shown when a name is not found: 1 of 5 or more.
#[must_use]
pub fn shown_when_missing(count: Overlap) -> bool {
    reaches(count, 1, 5)
}

/// Compares two counts by the fractions they stand for, without dividing: `Greater` when the first is the more alike. A count with
/// no trigrams (a union of zero) is worth nothing: less than any count with something in common and the same as one with nothing in
/// common, so that this is an order and not only a cross product.
#[must_use]
pub fn more_alike(first: Overlap, second: Overlap) -> std::cmp::Ordering {
    match (first.union, second.union) {
        (0, 0) => std::cmp::Ordering::Equal,
        (0, _) => 0_usize.cmp(&second.common),
        (_, 0) => first.common.cmp(&0),
        _ => {
            let left = first.common.saturating_mul(second.union);
            let right = second.common.saturating_mul(first.union);
            left.cmp(&right)
        }
    }
}
