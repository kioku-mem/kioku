//! The `message` check: a commit message gets the same scrutiny as the files.

use crate::private::{Setup, line_findings};
use crate::report::Outcome;
use crate::scan::MarkSet;

/// Judges the text of a commit message. Comment lines (starting with `#`) are ignored.
#[must_use]
pub fn check(text: &str, setup: &Setup) -> Vec<Outcome> {
    let terms = match setup {
        Setup::Loaded(terms) => Some(terms),
        Setup::Missing(_) | Setup::Disabled => None,
    };
    let mut outcomes = Vec::new();
    let mut problems = Vec::new();
    match setup {
        Setup::Missing(why) => problems.push(why.clone()),
        Setup::Disabled => outcomes.push(Outcome::skip(
            "message-list",
            "the list is switched off by configuration",
        )),
        Setup::Loaded(_) => {}
    }
    for (index, line) in text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.starts_with('#'))
    {
        let number = index.saturating_add(1);
        if !line.is_ascii() {
            problems.push(format!("line {number}: letter outside ASCII"));
        }
        for finding in line_findings(line, terms, MarkSet::Message) {
            problems.push(format!("line {number}: {finding}"));
        }
    }
    outcomes.push(Outcome::from_problems("message", problems));
    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use crate::terms::Terms;

    fn setup() -> Setup {
        Setup::Loaded(Terms::parse("zorblax\n"))
    }

    fn status(text: &str, setup: &Setup) -> Status {
        check(text, setup).last().unwrap().status
    }

    #[test]
    fn a_plain_message_passes() {
        let out = check("Add a probe\n\nIt keeps the checks honest.\n", &setup());
        assert_eq!((out[0].id, out[0].status), ("message", Status::Ok));
    }

    #[test]
    fn a_co_author_line_fails() {
        let trailer = ["Co-Authored", "-By: Someone <someone@example.com>"].concat();
        assert_eq!(
            status(&format!("Add a probe\n\n{trailer}\n"), &setup()),
            Status::Fail
        );
    }

    #[test]
    fn generic_signature_phrases_fail() {
        let phrase = ["Generated ", "with a tool"].concat();
        assert_eq!(
            status(&format!("Add a probe\n\n{phrase}\n"), &setup()),
            Status::Fail
        );
    }

    #[test]
    fn a_letter_outside_ascii_fails() {
        assert_eq!(status("Add a probe caf\u{e9}\n", &setup()), Status::Fail);
    }

    #[test]
    fn a_private_term_fails_without_repeating_it() {
        let out = check("Tune it for the zorblax box\n", &setup());
        let last = out.last().unwrap();
        assert_eq!(last.status, Status::Fail);
        assert!(last.details[0].starts_with("line 1:"));
        assert!(!last.details.join(" ").contains("zorblax"));
    }

    #[test]
    fn comment_lines_are_not_part_of_the_message() {
        assert_eq!(
            status("Add a probe\n# zorblax is only in a comment\n", &setup()),
            Status::Ok
        );
    }

    #[test]
    fn a_missing_list_fails() {
        assert_eq!(
            status("Add a probe\n", &Setup::Missing("how to declare".into())),
            Status::Fail
        );
    }

    #[test]
    fn a_disabled_list_is_skipped_aloud() {
        let out = check("Add a probe\n", &Setup::Disabled);
        assert_eq!((out[0].id, out[0].status), ("message-list", Status::Skip));
        assert_eq!(out.last().unwrap().status, Status::Ok);
    }
}
