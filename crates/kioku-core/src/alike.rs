//! Finding the pairs of texts that share enough of their words, without comparing every text with every other one.
//! A text is a sorted list of word numbers. A pair is found through the rarest words of its shorter text: if the
//! shorter text needs `needed` shared words, at least one of its first `len - needed + 1` rarest words is shared.

use std::collections::HashMap;

/// A pair of texts that share enough words: their places in the list, the words they share and the words of the
/// shorter one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Match {
    /// The place of the first text of the pair, the lower of the two.
    pub first: usize,
    /// The place of the second text of the pair.
    pub second: usize,
    /// How many distinct words they share.
    pub shared: usize,
    /// How many distinct words the shorter one has.
    pub shortest: usize,
    /// How many distinct words the longer one has.
    pub longest: usize,
}

/// Gives each distinct word a number, so that texts are compared as lists of numbers.
#[derive(Default)]
pub(crate) struct Numbers {
    given: HashMap<String, u32>,
}

impl Numbers {
    /// The text as a sorted list of the numbers of its distinct words.
    pub(crate) fn of(&mut self, words: &[String]) -> Vec<u32> {
        let mut found: Vec<u32> = words
            .iter()
            .map(|word| {
                let next = u32::try_from(self.given.len()).unwrap_or(u32::MAX);
                *self.given.entry(word.clone()).or_insert(next)
            })
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

fn shared_words(one: &[u32], other: &[u32]) -> usize {
    let (mut a, mut b, mut shared) = (0, 0, 0_usize);
    while let (Some(x), Some(y)) = (one.get(a), other.get(b)) {
        match x.cmp(y) {
            std::cmp::Ordering::Less => a = a.saturating_add(1),
            std::cmp::Ordering::Greater => b = b.saturating_add(1),
            std::cmp::Ordering::Equal => {
                shared = shared.saturating_add(1);
                a = a.saturating_add(1);
                b = b.saturating_add(1);
            }
        }
    }
    shared
}

/// The texts with a word, from the shortest to the longest, and for each word the positions of the texts that hold it.
struct Index {
    order: Vec<usize>,
    postings: HashMap<u32, Vec<usize>>,
}

impl Index {
    fn build(texts: &[Vec<u32>]) -> Self {
        let mut order: Vec<usize> = (0..texts.len())
            .filter(|place| texts.get(*place).is_some_and(|words| !words.is_empty()))
            .collect();
        order.sort_by_key(|place| (texts.get(*place).map_or(0, Vec::len), *place));
        let mut postings: HashMap<u32, Vec<usize>> = HashMap::new();
        for (position, place) in order.iter().enumerate() {
            for word in texts.get(*place).into_iter().flatten() {
                postings.entry(*word).or_default().push(position);
            }
        }
        Self { order, postings }
    }

    /// The words of a text, the ones held by the fewest texts first.
    fn rarest(&self, words: &[u32]) -> Vec<u32> {
        let mut rarest = words.to_vec();
        rarest.sort_by_key(|word| (self.postings.get(word).map_or(0, Vec::len), *word));
        rarest
    }
}

/// The pairs that the text at `position` of the order makes with a longer text.
fn pairs_of(
    index: &Index,
    texts: &[Vec<u32>],
    position: usize,
    needed: fn(usize) -> usize,
    seen: &mut [usize],
) -> Vec<Match> {
    let Some(place) = index.order.get(position) else {
        return Vec::new();
    };
    let Some(words) = texts.get(*place) else {
        return Vec::new();
    };
    let need = needed(words.len()).max(1);
    let probes = words.len().saturating_sub(need).saturating_add(1);
    let mut found = Vec::new();
    for word in index.rarest(words).iter().take(probes) {
        let holders = index.postings.get(word).map_or(&[][..], Vec::as_slice);
        let from = holders.partition_point(|held| *held <= position);
        for held in holders.iter().skip(from) {
            let Some(mark) = seen.get_mut(*held) else {
                continue;
            };
            if *mark == position {
                continue;
            }
            *mark = position;
            let Some(other_place) = index.order.get(*held) else {
                continue;
            };
            let other = texts.get(*other_place).map_or(&[][..], Vec::as_slice);
            let shared = shared_words(words, other);
            if shared >= need {
                found.push(Match {
                    first: *place.min(other_place),
                    second: *place.max(other_place),
                    shared,
                    shortest: words.len(),
                    longest: other.len().max(words.len()),
                });
            }
        }
    }
    found
}

/// Every pair of texts of `texts` that share at least `needed(len)` words, where `len` is the number of words of
/// the shorter text of the pair. `needed` never gives 0 or more than `len` for a `len` of 1 or more. A text with no
/// word is in no pair. The pairs come in no particular order.
pub(crate) fn pairs(texts: &[Vec<u32>], needed: fn(usize) -> usize) -> Vec<Match> {
    let index = Index::build(texts);
    let mut seen: Vec<usize> = vec![usize::MAX; index.order.len()];
    (0..index.order.len())
        .flat_map(|position| pairs_of(&index, texts, position, needed, &mut seen))
        .collect()
}

/// The least number of shared words that makes two memories alike: 0.7 of the shorter one, rounded up.
pub(crate) fn needed_for_memories(shortest: usize) -> usize {
    shortest.saturating_mul(7).saturating_add(9) / 10
}

/// The least number of shared words that makes two tasks alike: more than half of the shorter one.
pub(crate) fn needed_for_tasks(shortest: usize) -> usize {
    (shortest / 2).saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task_words::Likeness;

    fn likeness(shared: usize, shortest: usize) -> Likeness {
        Likeness {
            shared,
            shortest,
            longest: shortest,
        }
    }

    #[test]
    fn the_least_shared_is_what_the_floors_of_the_language_piece_ask() {
        for shortest in 1..=80 {
            let memories = (0..=shortest)
                .find(|shared| likeness(*shared, shortest).reaches_drawer_floor())
                .unwrap_or(usize::MAX);
            assert_eq!(needed_for_memories(shortest), memories, "{shortest}");
            let tasks = (0..=shortest)
                .find(|shared| likeness(*shared, shortest).alike())
                .unwrap_or(usize::MAX);
            assert_eq!(needed_for_tasks(shortest), tasks, "{shortest}");
        }
    }

    fn brute(texts: &[Vec<u32>], needed: fn(usize) -> usize) -> Vec<(usize, usize, usize)> {
        let mut found = Vec::new();
        for (a, one) in texts.iter().enumerate() {
            for (b, other) in texts.iter().enumerate().skip(a.saturating_add(1)) {
                let shortest = one.len().min(other.len());
                let shared = shared_words(one, other);
                if shortest > 0 && shared >= needed(shortest) {
                    found.push((a, b, shared));
                }
            }
        }
        found
    }

    fn fast(texts: &[Vec<u32>], needed: fn(usize) -> usize) -> Vec<(usize, usize, usize)> {
        let mut found: Vec<(usize, usize, usize)> = pairs(texts, needed)
            .into_iter()
            .map(|pair| (pair.first, pair.second, pair.shared))
            .collect();
        found.sort_unstable();
        found
    }

    /// A list of texts made from a fixed pseudo-random sequence, with a few common words and many rare ones.
    fn texts(count: usize, seed: u64) -> Vec<Vec<u32>> {
        let mut state = seed;
        let mut next = move |limit: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33).checked_rem(limit).unwrap_or(0)
        };
        (0..count)
            .map(|_| {
                let size = usize::try_from(next(14)).unwrap_or(0);
                let mut words: Vec<u32> = (0..size)
                    .map(|_| {
                        let word = if next(3) == 0 { next(6) } else { next(40) };
                        u32::try_from(word).unwrap_or(0)
                    })
                    .collect();
                words.sort_unstable();
                words.dedup();
                words
            })
            .collect()
    }

    #[test]
    fn the_fast_search_finds_what_comparing_everything_finds() {
        for seed in 1..=40 {
            let list = texts(60, seed);
            assert_eq!(
                fast(&list, needed_for_memories),
                brute(&list, needed_for_memories),
                "memories, seed {seed}"
            );
            assert_eq!(
                fast(&list, needed_for_tasks),
                brute(&list, needed_for_tasks),
                "tasks, seed {seed}"
            );
        }
    }

    #[test]
    fn a_text_with_no_word_is_in_no_pair_and_the_first_of_a_pair_is_the_lower_place() {
        let list = vec![vec![], vec![1, 2], vec![], vec![1, 2, 3]];
        let found = pairs(&list, needed_for_memories);
        assert_eq!(
            found,
            vec![Match {
                first: 1,
                second: 3,
                shared: 2,
                shortest: 2,
                longest: 3
            }]
        );
    }

    #[test]
    fn numbers_are_given_once_to_each_word_and_a_text_is_sorted_and_distinct() {
        let mut numbers = Numbers::default();
        let words = |items: &[&str]| -> Vec<String> {
            items.iter().map(|item| (*item).to_owned()).collect()
        };
        let one = numbers.of(&words(&["b", "a", "b"]));
        let two = numbers.of(&words(&["a", "c"]));
        assert_eq!(one.len(), 2);
        assert_eq!(shared_words(&one, &two), 1);
    }
}
