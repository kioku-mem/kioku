//! The tools of the session and the generic tool: `memory_session`, `memory_close_session` and `memory_command`.

use crate::fields::{Field, Kind, Values, escaped, needed, optional};
use crate::spec::{Build, Refused, Run, Spec, Words, options_of};
use kioku_cli::served::is_session_name;
use kioku_cli::tool_names::tool_of_words;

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
        "A short key of the note, for agree, pending and drop; the same key replaces the note.",
    ),
    optional(
        "text",
        Kind::Text,
        "The text of the note, for agree and pending: one line that fits.",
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
    always: false,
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
        Kind::Texts,
        "The words of the command without the word kioku, one word per item, for example [\"list\", \"--all\"].",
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

/// True when every option of the words has a field in `tool`, so that the tool with a name can say the command. The
/// terminal skips a first `--`, so it is not the lone `--` that ends the options.
fn its_tool_says_it(tool: &str, words: &[String]) -> bool {
    let words = words.strip_prefix(&["--".to_owned()]).unwrap_or(words);
    let Some((_, spec)) = crate::catalog::find(tool) else {
        return false;
    };
    let known = spec.options();
    options_of(words).all(|option| known.contains(option))
}

fn command(values: &Values) -> Result<Run, Refused> {
    let words = values.list("words");
    if is_hook(words) {
        return Err(Refused {
            cause: "the hook command does not run through this server".to_owned(),
            hint: r#"platform hooks run from the kioku terminal command; this tool runs the other commands, for example {"words": ["list"]}"#.to_owned(),
        });
    }
    if let Some(tool) = tool_of_words(words).filter(|tool| its_tool_says_it(tool, words)) {
        let command = kioku_cli::tool_names::command_of(tool).unwrap_or_default();
        let word = command.split(' ').next().unwrap_or_default();
        return Err(Refused {
            cause: format!("{word} has its own tool: {tool}"),
            hint: format!(
                "call {tool} with its fields; this tool runs the commands that have no tool of their own, and an option that the tool of a command has no field for, for example {{\"words\": [\"list\"]}}"
            ),
        });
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
    description: "Runs a command of Kioku, given as a list of words, that no tool with a name can say: list, wire, link, pin, edit, move, reopen and the rest, or an option that a tool has no field for. A hint that prints such an option, as --keep-all or --relay, runs here. A command whose tool can say all of it is refused with the name of that tool. (command `kioku <words>`)",
    fields: &COMMAND_FIELDS,
    reads: false,
    always: false,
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
