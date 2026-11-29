//! The two things the server decides before it runs a command: nothing runs without a caller, and the command `hook`
//! does not run.

use crate::outcome;
use rmcp::model::CallToolResult;
use std::ffi::OsString;

/// The environment variable that says who calls.
pub const AGENT_VAR: &str = "KIOKU_AGENT";

/// True when the first word is `hook`, or when it is `--` and the second is `hook`: the terminal skips a first `--`.
fn is_hook(args: &[String]) -> bool {
    let mut words = args.iter().map(String::as_str);
    match words.next() {
        Some("hook") => true,
        Some("--") => words.next() == Some("hook"),
        _ => false,
    }
}

/// The refusal of the server itself for this call, or `None` when the command may run. The caller is looked at
/// first, then the command.
#[must_use]
pub fn check(agent: Option<OsString>, args: &[String]) -> Option<CallToolResult> {
    let named = agent
        .and_then(|value| value.into_string().ok())
        .is_some_and(|name| !name.is_empty());
    if !named {
        return Some(outcome::refusal(
            "KIOKU_AGENT is not set; the program that launches this server must set it",
            "set KIOKU_AGENT in the environment of the program that launches kioku-mcp; the tool cannot set it",
        ));
    }
    if is_hook(args) {
        return Some(outcome::refusal(
            "the hook command does not run through this server",
            r#"platform hooks run from the kioku terminal command; this tool runs the other commands, for example {"args": ["list"]}"#,
        ));
    }
    None
}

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

    #[test]
    fn a_missing_empty_or_foreign_caller_is_refused_before_the_command_is_looked_at() {
        for agent in [None, Some(OsString::new())] {
            assert!(check(agent, &words(&["hook"])).is_some());
        }
        assert!(check(Some(OsString::from("bo")), &words(&["list"])).is_none());
        assert!(check(Some(OsString::from("bo")), &words(&["hook"])).is_some());
    }

    #[cfg(unix)]
    #[test]
    fn a_caller_that_is_not_utf8_is_refused() {
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(vec![0x66, 0xff, 0x6f]);
        assert!(check(Some(odd), &words(&["list"])).is_some());
    }
}
