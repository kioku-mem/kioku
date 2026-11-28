//! Finding what a text cites: the ids of tasks and the numbers of memories, each once and where it first stands.

use std::collections::HashSet;

/// Whether a letter or a digit or `_` stands there: what sticks a cited thing to the words around it.
fn sticks(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The ids of tasks that a text cites, each once, with the place of the first time: `<id of a drawer>-<4 lowercase
/// letters or digits>`, standing alone, with no letter, digit, `_` or `-` before or after.
pub(crate) fn cited_ids(text: &str, drawers: &HashSet<String>) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut at = 0_usize;
    let mut token = String::new();
    let mut start = 0_usize;
    for c in text.chars().chain(std::iter::once(' ')) {
        if sticks(c) || c == '-' {
            if token.is_empty() {
                start = at;
            }
            token.push(c);
        } else if !token.is_empty() {
            if is_id(&token, drawers) && !found.iter().any(|(_, seen)| *seen == token) {
                found.push((start, token.clone()));
            }
            token.clear();
        }
        at = at.saturating_add(1);
    }
    found
}

fn is_id(token: &str, drawers: &HashSet<String>) -> bool {
    let letters: Vec<char> = token.chars().collect();
    let Some(cut) = letters.len().checked_sub(5) else {
        return false;
    };
    let (head, tail) = letters.split_at(cut);
    let ends_well = matches!(tail.first(), Some('-'))
        && tail
            .iter()
            .skip(1)
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let drawer: String = head.iter().collect();
    ends_well && drawers.contains(&drawer)
}

/// The numbers of memories that a text cites, each once, with the place of the first time: `#` and 1 to 18 digits,
/// with no letter, digit, `_` or `#` before and no letter, digit or `_` after.
pub(crate) fn cited_numbers(text: &str) -> Vec<(usize, i64)> {
    let letters: Vec<char> = text.chars().collect();
    let mut found: Vec<(usize, i64)> = Vec::new();
    for (at, c) in letters.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|i| letters.get(i));
        if *c != '#' || before.is_some_and(|b| sticks(*b) || *b == '#') {
            continue;
        }
        let digits: String = letters
            .iter()
            .skip(at.saturating_add(1))
            .take_while(|d| d.is_ascii_digit())
            .collect();
        let after = letters.get(at.saturating_add(1).saturating_add(digits.len()));
        if digits.is_empty() || digits.len() > 18 || after.is_some_and(|a| sticks(*a)) {
            continue;
        }
        if let Ok(number) = digits.parse::<i64>()
            && !found.iter().any(|(_, seen)| *seen == number)
        {
            found.push((at, number));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawers() -> HashSet<String> {
        ["home", "my-app"].map(str::to_owned).into_iter().collect()
    }

    #[test]
    fn an_id_is_a_drawer_a_dash_and_four_letters_or_digits_standing_alone() {
        let found = cited_ids(
            "see home-ab12, (my-app-9z9z) and home-ab12 again",
            &drawers(),
        );
        assert_eq!(
            found,
            [(4, "home-ab12".to_owned()), (16, "my-app-9z9z".to_owned())]
        );
        for text in [
            "ahome-ab12",
            "home-ab123",
            "home-AB12",
            "home-ab12-",
            "-home-ab12",
            "home_home-ab12",
            "other-ab12",
            "home-ab1",
            "my-app-ab12x",
        ] {
            assert!(cited_ids(text, &drawers()).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_number_is_a_hash_and_up_to_eighteen_digits_standing_alone() {
        assert_eq!(cited_numbers("#12 and (#7), #12 again"), [(0, 12), (9, 7)]);
        assert_eq!(
            cited_numbers("#999999999999999999"),
            [(0, 999_999_999_999_999_999)]
        );
        for text in [
            "a#12",
            "##12",
            "#12a",
            "#12_",
            "#",
            "# 12",
            "#1234567890123456789",
            "1#2",
        ] {
            assert!(cited_numbers(text).is_empty(), "{text}");
        }
    }
}
