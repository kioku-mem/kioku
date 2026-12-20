//! The words of the notice that a close of the turn gives the model, and how it is kept within its limit. What a person
//! wrote (the names of files) goes in as data: cut, escaped and between quotes.

use crate::bounce_keys::tail;
use crate::bounce_plan::{Fact, Notice};

/// The most UTF-16 units a notice has, which is what the platform lets a hook add to the conversation.
pub(crate) const LIMIT: usize = 10_000;
/// The most letters of a file name that the notice shows.
const NAME_LETTERS: usize = 60;
/// The most file names a fact names.
const NAMES: usize = 3;

pub(crate) const HEAD: &str = "Before closing the turn: ";
const BODY: &str = ". In this turn no Kioku command moved your ladder. If this closes, changes or drops a step, or brings a decision, note it now (kioku edit, kioku move, kioku open, kioku close or kioku save); if it moves nothing, go on and finish: the same will not bounce again until you note something or take another task. Your ladder: kioku ladder.";

/// How many UTF-16 units a text has.
pub(crate) fn units(text: &str) -> usize {
    text.chars()
        .map(char::len_utf16)
        .fold(0, usize::saturating_add)
}

/// A file name for the model: its first 60 letters, with every control character, the separators of line of Unicode
/// and the characters from 0x80 to 0x9f written as `\u{<hex>}`, the quote and the backslash escaped with a backslash,
/// and quotes around it.
pub(crate) fn name(raw: &str) -> String {
    quote(raw, NAME_LETTERS)
}

/// Text that a person wrote, for the model: its first `letters` letters, with every control character, the separators of
/// line of Unicode and the characters from 0x80 to 0x9f written as `\u{<hex>}`, the quote and the backslash escaped with
/// a backslash, and quotes around it.
pub(crate) fn quote(raw: &str, letters: usize) -> String {
    let mut out = String::from("\"");
    for c in raw.chars().take(letters) {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                out.push_str("\\u{");
                let hex = format!("{:x}", u32::from(c));
                out.push_str(&hex);
                out.push('}');
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn fact_text(fact: &Fact) -> String {
    match fact {
        Fact::Commit { drawer } => format!("you made a commit in drawer {drawer}"),
        Fact::Batch {
            drawer,
            count,
            names,
        } => {
            let shown: Vec<String> = names.iter().take(NAMES).map(|n| name(n)).collect();
            let more = count.saturating_sub(shown.len());
            let rest = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            let noun = if *count == 1 { "file" } else { "files" };
            format!(
                "you changed {count} {noun} of drawer {drawer} ({}{rest})",
                shown.join(", ")
            )
        }
    }
}

/// The notice: what happened, what it asks and, at the end, the keys. When the facts do not fit in `LIMIT` units the
/// last ones are said as `and <n> more`; the keys of all of them are in the tail anyway.
pub(crate) fn notice(plan: &Notice) -> String {
    let texts: Vec<String> = plan.facts.iter().map(fact_text).collect();
    let tail = tail(&plan.keys);
    let fixed = units(HEAD)
        .saturating_add(units(BODY))
        .saturating_add(units(&tail));
    let total = texts.len().saturating_add(plan.left_out);
    let mut shown = texts.len();
    loop {
        let facts: Vec<&str> = texts.iter().take(shown).map(String::as_str).collect();
        let mut said = facts.join("; ");
        let unsaid = total.saturating_sub(shown);
        if unsaid > 0 {
            if !said.is_empty() {
                said.push_str("; ");
            }
            said.push_str("and ");
            said.push_str(&unsaid.to_string());
            said.push_str(" more");
        }
        if shown == 0 || fixed.saturating_add(units(&said)) <= LIMIT {
            return format!("{HEAD}{said}{BODY}{tail}");
        }
        shown = shown.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a name is cut at 60 letters, not 60 bytes, and what is dangerous in it is written as text.
    #[test]
    fn a_name_is_cut_by_letters_and_escaped() {
        assert_eq!(name("gate.rs"), "\"gate.rs\"");
        assert_eq!(name(&"a".repeat(70)), format!("\"{}\"", "a".repeat(60)));
        assert_eq!(
            name(&"\u{1f600}".repeat(70)),
            format!("\"{}\"", "\u{1f600}".repeat(60))
        );
        assert_eq!(name("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(
            name("l1\nl2\t\u{1b}\u{7f}\u{85}\u{9f}\u{2028}\u{2029}\u{a0}\u{e9}"),
            "\"l1\\u{a}l2\\u{9}\\u{1b}\\u{7f}\\u{85}\\u{9f}\\u{2028}\\u{2029}\u{a0}\u{e9}\""
        );
        assert_eq!(name("a\0b"), "\"a\\u{0}b\"");
    }

    // the units are the UTF-16 ones: an emoji is two and an accent is one.
    #[test]
    fn the_limit_counts_utf16_units_and_not_letters() {
        assert_eq!(units("abc"), 3);
        assert_eq!(units("\u{e9}"), 1);
        assert_eq!(units("\u{1f600}"), 2);
        let big = |letters: usize| Notice {
            facts: (0..30)
                .map(|n| Fact::Batch {
                    drawer: format!("d{n}"),
                    count: 3,
                    names: vec!["\u{1f600}".repeat(60); 3],
                })
                .collect(),
            left_out: 0,
            keys: vec!["0123456789abcdef".to_owned(); letters],
        };
        let text = notice(&big(30));
        assert!(units(&text) <= LIMIT, "{}", units(&text));
        assert!(
            text.chars().count() < LIMIT,
            "letters would have let it pass"
        );
        assert!(text.contains(" more"));
        assert!(text.ends_with("0123456789abcdef)"));
        let few = Notice {
            facts: vec![Fact::Commit {
                drawer: "forge".to_owned(),
            }],
            left_out: 0,
            keys: vec!["0123456789abcdef".to_owned()],
        };
        let short = notice(&few);
        assert!(short.starts_with(
            "Before closing the turn: you made a commit in drawer forge. In this turn"
        ));
        assert!(!short.contains(" more"));
    }

    // facts say how many files, name at most three, and say how many more.
    #[test]
    fn a_batch_names_three_files_and_counts_the_rest() {
        let one = Fact::Batch {
            drawer: "f".to_owned(),
            count: 1,
            names: vec!["a.rs".to_owned()],
        };
        assert_eq!(fact_text(&one), "you changed 1 file of drawer f (\"a.rs\")");
        let names: Vec<String> = ["a", "b", "c", "d", "e"]
            .iter()
            .map(|n| (*n).to_owned())
            .collect();
        let five = Fact::Batch {
            drawer: "f".to_owned(),
            count: 5,
            names,
        };
        assert_eq!(
            fact_text(&five),
            "you changed 5 files of drawer f (\"a\", \"b\", \"c\" and 2 more)"
        );
    }

    // the notice has at most 10000 units: with exactly 10000 it is whole, and with one more the last fact is only counted.
    #[test]
    fn a_notice_of_exactly_the_limit_is_whole_and_one_unit_more_is_cut() {
        let make = |letters: usize| Notice {
            facts: vec![Fact::Commit {
                drawer: "d".repeat(letters),
            }],
            left_out: 0,
            keys: Vec::new(),
        };
        let room = LIMIT - units(&notice(&make(0)));
        let whole = notice(&make(room));
        assert_eq!(units(&whole), LIMIT);
        assert!(whole.contains(&"d".repeat(room)));
        let cut = notice(&make(room + 1));
        assert!(units(&cut) <= LIMIT, "{}", units(&cut));
        assert!(
            cut.contains("Before closing the turn: and 1 more."),
            "{cut}"
        );
    }

    // what does not fit in the keys of a notice is counted in its text, with the facts or alone.
    #[test]
    fn what_did_not_fit_in_the_keys_is_counted_in_the_text() {
        let said = |facts: usize, left_out: usize| {
            notice(&Notice {
                facts: (0..facts)
                    .map(|n| Fact::Commit {
                        drawer: format!("d{n}"),
                    })
                    .collect(),
                left_out,
                keys: Vec::new(),
            })
        };
        assert!(
            said(2, 3).contains("drawer d0; you made a commit in drawer d1; and 3 more."),
            "{}",
            said(2, 3)
        );
        assert!(said(0, 2).contains("Before closing the turn: and 2 more."));
        assert!(!said(2, 0).contains(" more"));
    }
}
