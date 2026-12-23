//! The tools of the session and the generic tool: `memory_session`, `memory_close_session` and `memory_command`.

use crate::fields::{Field, Kind, Values, escaped, needed, optional};
use crate::spec::{Build, Refused, Run, Spec, Words};
use kioku_cli::served::{OfThePerson, is_session_name, of_the_person};
use std::ffi::OsString;

const SESSION: &str = "The name of a session that an earlier answer printed (session <name> | ...), to keep its notes when the server was started again; leave it out for the session of this server.";

/// The session the call gives, when it is a session name.
fn given_session(values: &Values) -> Result<Option<String>, Refused> {
    match values.one("session") {
        None => Ok(None),
        Some(name) if is_session_name(name) => Ok(Some(name.to_owned())),
        Some(name) => Err(Refused {
            cause: format!(
                "the field session takes a session name, not \"{}\"",
                escaped(name)
            ),
            hint: "a session name is 1 to 128 letters, digits, - and _, as an earlier answer printed it after the word session".to_owned(),
        }),
    }
}

/// The call of these words in the session the call gives.
fn in_session(words: Words, values: &Values) -> Result<Run, Refused> {
    let session = given_session(values)?;
    Ok(Run {
        session,
        ..words.run()
    })
}

const SESSION_FIELDS: [Field; 5] = [
    needed(
        "do",
        Kind::OneOf(&["show", "agree", "pending", "drop"]),
        "show lists the notes; agree keeps how you and the person agreed to work; pending keeps what is left to review; drop takes a note out.",
    ),
    optional(
        "key",
        Kind::Text,
        "A short key of the note, for agree, pending and drop: one word of letters, digits, - and _, up to 24 letters (for example check-tests); the same key replaces the note.",
    ),
    optional(
        "text",
        Kind::Text,
        "The text of the note, for agree and pending: one line, 200 letters at most.",
    ),
    optional(
        "from",
        Kind::Text,
        "For pending: who brought what is left to review.",
    ),
    optional("session", Kind::Text, SESSION),
];

fn session(values: &Values) -> Result<Run, Refused> {
    let mut rest = vec![values.one("do").unwrap_or_default()];
    rest.extend(values.one("key"));
    rest.extend(values.one("text"));
    let words = Words::of("session")
        .value("from", values.one("from"))
        .rest(rest);
    in_session(words, values)
}

/// `memory_session`.
pub const SESSION_TOOL: Spec = Spec {
    command: "session",
    title: "Notes of the session",
    description: "Keeps the notes of this session that must outlive a long conversation: how you and the person agreed to work (agree) and what is left to review (pending); show lists them and drop takes one out. The session is the one the client gives or else one the server makes; its answers print its name, which session gives back. (command `kioku session`)",
    fields: &SESSION_FIELDS,
    reads: false,
    always: true,
    words: Build::Checked(session),
};

const CLOSE_FIELDS: [Field; 1] = [optional("session", Kind::Text, SESSION)];

fn close_session(values: &Values) -> Result<Run, Refused> {
    in_session(Words::of("session close"), values)
}

/// `memory_close_session`.
pub const CLOSE_SESSION: Spec = Spec {
    command: "session close",
    title: "Close the session",
    description: "Closes the session when the person says it is over. It answers what is still open, each line with the call that settles it, and archives nothing while something is: call it again until it says the session is archived. (command `kioku session close`)",
    fields: &CLOSE_FIELDS,
    reads: false,
    always: false,
    words: Build::Checked(close_session),
};

const COMMAND_FIELDS: [Field; 2] = [
    needed(
        "words",
        Kind::Line,
        "The command: a list of its words without the word kioku, for example [\"list\", \"--all\"], or one line as a hint printed it, for example kioku list --all, split as a shell splits it (quotes group) with nothing expanded.",
    ),
    optional(
        "input",
        Kind::Text,
        "The text that a body or a text of - reads, for a command that takes one.",
    ),
];

/// True when the first word is `hook`, or when it is `--` and the second is `hook`: the terminal skips a first `--`.
fn is_hook(words: &[String]) -> bool {
    let mut words = words.iter().map(String::as_str);
    match words.next() {
        Some("hook") => true,
        Some("--") => words.next() == Some("hook"),
        _ => false,
    }
}

/// The refusal of a command that only the person runs, in a terminal.
fn left_to_the_person(why: OfThePerson) -> Refused {
    let (cause, hint) = match why {
        OfThePerson::House => (
            "the commands admin and setup are for only the owner of the house, so they do not run through this server",
            r#"the person runs them in a terminal; {"words": ["help", "admin"]} says what they do"#,
        ),
        OfThePerson::Machine => (
            "crossing with another machine does not run through this server",
            r#"the person runs `kioku sync peer` in a terminal; this tool says how the crossings stand with {"words": ["sync", "status"]}"#,
        ),
        OfThePerson::File => (
            "a command that reads or writes a file it names does not run through this server",
            r#"the person runs `kioku import`, `kioku sync export --out` and `kioku sync import --in` in a terminal; {"words": ["sync", "status"]} runs here"#,
        ),
    };
    Refused {
        cause: cause.to_owned(),
        hint: hint.to_owned(),
    }
}

fn command(values: &Values) -> Result<Run, Refused> {
    let words = values.list("words");
    if is_hook(words) {
        return Err(Refused {
            cause: "the hook command does not run through this server".to_owned(),
            hint: r#"platform hooks run from the kioku terminal command; this tool runs the other commands, for example {"words": ["list"]}"#.to_owned(),
        });
    }
    let args: Vec<OsString> = words.iter().map(OsString::from).collect();
    if let Some(why) = of_the_person(&args) {
        return Err(left_to_the_person(why));
    }
    Ok(Run {
        args: words.to_vec(),
        input: values.one("input").map(str::to_owned),
        session: None,
    })
}

/// `memory_command`.
pub const COMMAND: Spec = Spec {
    command: "",
    title: "Run another command",
    description: "Runs any command of Kioku from its words: a list, as [\"list\", \"--all\"], or one line as a hint printed it, as kioku list --all. The tools with a name are the way for what they say; this one runs the rest (list, wire, link, pin, edit, move, reopen) and any line a hint printed, copied as it is, in the same session. hook, admin, setup, import and sync peer do not run here, nor sync with a file: the person runs them in a terminal. (command `kioku <words>`)",
    fields: &COMMAND_FIELDS,
    reads: false,
    always: true,
    words: Build::Checked(command),
};

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn hook_is_the_first_word_or_the_second_after_a_double_dash() {
        assert!(is_hook(&words(&["hook"])));
        assert!(is_hook(&words(&["hook", "claude-code", "session-start"])));
        assert!(is_hook(&words(&["--", "hook", "x"])));
        assert!(!is_hook(&words(&["jot", "hook"])));
        assert!(!is_hook(&words(&["search", "--", "hook"])));
        assert!(!is_hook(&words(&["--", "--", "hook"])));
        assert!(!is_hook(&words(&["--"])));
        assert!(!is_hook(&[]));
    }
}
