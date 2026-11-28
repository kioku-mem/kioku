//! The hint for a number that a terminal ate. In a terminal a hash starts a comment, so `kioku show #5` reaches the
//! program as `kioku show`: the number and the rest of the line are gone. The program cannot know that, but it knows
//! that a number is missing, and says how to write it.

use crate::failure::Failure;
use crate::parsed::Parsed;

/// The options that carry the number of a memory.
const NUMBER_OPTIONS: [&str; 3] = ["--proof", "--decision", "--merge"];

/// The line that explains the loss and shows the command written without the hash.
#[must_use]
pub(crate) fn hint(example: &str) -> String {
    format!(
        "hint: in a terminal # starts a comment and the rest of the line is lost, so a number written with # never arrives; write the number without #, for example `{example}`"
    )
}

/// The usage failure `failure` with the hint added on a line of its own.
#[must_use]
pub(crate) fn with_hint(failure: &Failure, example: &str) -> Failure {
    Failure {
        message: format!("{}\n{}", failure.message, hint(example)),
        code: failure.code,
        whole: failure.whole,
    }
}

/// The words of a command that takes `numbers` numbers first, as the usage line `usage` says: the failure of
/// `Parsed::exactly`, with the hint when the number is what is missing, that is, when there are fewer words than
/// numbers. A number that is there and is wrong, or any other word that is missing, gets no hint.
pub(crate) fn exactly_numbered<'a>(
    parsed: &'a Parsed,
    count: usize,
    usage: &str,
    (numbers, example): (usize, &str),
) -> Result<&'a [String], Failure> {
    parsed.exactly(count, usage).map_err(|failure| {
        if parsed.words.len() <= numbers {
            with_hint(&failure, example)
        } else {
            failure
        }
    })
}

/// The example that goes with an option that carries a memory number, when `option` is one of them.
#[must_use]
pub(crate) fn option_example(option: &str) -> Option<String> {
    NUMBER_OPTIONS
        .contains(&option)
        .then(|| format!("{option} 5"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_comment_and_never_shows_a_hashed_number() {
        let text = hint("kioku show 5");
        assert!(text.contains("comment"));
        assert!(text.contains("`kioku show 5`"));
        assert!(!text.contains("#5"));
    }

    #[test]
    fn the_failure_keeps_its_code_and_its_message() {
        let failure = with_hint(
            &Failure::usage("usage: kioku show <number>"),
            "kioku show 5",
        );
        assert_eq!(failure.code, crate::failure::USAGE);
        assert!(
            failure
                .message
                .starts_with("usage: kioku show <number>\nhint: ")
        );
    }

    #[test]
    fn only_the_options_with_a_memory_number_have_an_example() {
        assert_eq!(option_example("--proof").as_deref(), Some("--proof 5"));
        assert_eq!(
            option_example("--decision").as_deref(),
            Some("--decision 5")
        );
        assert_eq!(option_example("--merge").as_deref(), Some("--merge 5"));
        assert_eq!(option_example("--reason"), None);
    }
}
