//! The way forward that goes behind a refusal of the command-line reader and at the end of the line of a house that
//! does not answer. Every text here is fixed: nothing the caller typed is repeated in it. The option that a text
//! names is one the reader already knows, so what it names comes from the program and not from the command line.

use crate::failure::Failure;

/// The last part of the line of a house that does not answer: where to look and whom to tell.
pub(crate) const UNREACHABLE: &str = "look at KIOKU_HOME, which has to name the folder of the house; if it does and this stays, tell the owner of the house";

/// The failure `failure` with a line `hint: <text>` added for each of `lines`.
fn with_lines(failure: Failure, lines: &[String]) -> Failure {
    let mut message = failure.message;
    for line in lines {
        message.push_str("\nhint: ");
        message.push_str(line);
    }
    Failure {
        message,
        code: failure.code,
        whole: failure.whole,
    }
}

/// The failure of an option that no command knows, with where the usage is read and how to write a dash.
pub(crate) fn unknown_option(failure: Failure) -> Failure {
    with_lines(
        failure,
        &[
            "no command takes this option; a command that lacks a word it needs says its usage line, which lists its options, for example `kioku open`".to_owned(),
            "to write a text that starts with a dash, put `--` before it".to_owned(),
        ],
    )
}

/// The failure of an option that lost its value, with how to give it. `option` is the name, without dashes, of an
/// option the reader knows.
pub(crate) fn missing_value(failure: Failure, option: Option<&str>) -> Failure {
    let line = match option {
        Some(name) => format!(
            "give the value right after the option, as in `--{name} <value>`, or joined with an equals sign, as in `--{name}=<value>`"
        ),
        None => {
            "an option that takes a value is followed by it, as in `--option <value>`".to_owned()
        }
    };
    with_lines(failure, &[line])
}

/// The failure of an option that takes no value and got one, with how to write it. `option` is the name, without
/// dashes, of an option the reader knows.
pub(crate) fn extra_value(failure: Failure, option: Option<&str>) -> Failure {
    let line = match option {
        Some(name) => format!(
            "--{name} takes no value; write the option alone, as in `--{name}`, with no value joined to it"
        ),
        None => "this option takes no value; write the option alone, with no value joined to it"
            .to_owned(),
    };
    with_lines(failure, &[line])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_go_behind_the_message_and_keep_its_code() {
        let failure = with_lines(
            Failure::usage("first"),
            &["one".to_owned(), "two".to_owned()],
        );
        assert_eq!(failure.message, "first\nhint: one\nhint: two");
        assert_eq!(failure.code, crate::failure::USAGE);
        assert!(!failure.whole);
    }

    #[test]
    fn no_text_is_a_way_to_a_help_a_comment_or_a_hash() {
        let texts = [
            unknown_option(Failure::usage("x")).message,
            missing_value(Failure::usage("x"), Some("drawer")).message,
            missing_value(Failure::usage("x"), None).message,
            extra_value(Failure::usage("x"), Some("all")).message,
            extra_value(Failure::usage("x"), None).message,
            UNREACHABLE.to_owned(),
        ];
        for text in texts {
            let lowered = text.to_lowercase();
            assert!(!lowered.contains("help"), "{text}");
            assert!(!lowered.contains("comment"), "{text}");
            assert!(!text.contains('#'), "{text}");
            assert!(text.is_ascii(), "{text}");
        }
    }

    #[test]
    fn the_way_of_a_house_that_does_not_answer_says_where_to_look_and_whom_to_tell() {
        assert!(!UNREACHABLE.contains(" | "));
        assert!(!UNREACHABLE.contains('\n'));
        assert!(UNREACHABLE.contains("KIOKU_HOME"));
        assert!(UNREACHABLE.contains("owner"));
    }

    #[test]
    fn a_value_that_is_not_wanted_is_named_without_the_equals_sign() {
        let text = extra_value(Failure::usage("x"), Some("all")).message;
        assert!(text.contains("--all"));
        assert!(!text.contains("--all="));
        assert!(text.contains("value"));
    }

    #[test]
    fn a_missing_value_is_shown_between_angle_brackets() {
        let text = missing_value(Failure::usage("x"), Some("drawer")).message;
        assert!(text.contains("--drawer <value>"));
    }
}
