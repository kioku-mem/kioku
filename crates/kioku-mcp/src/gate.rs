//! What the server decides before it looks at a call: nothing runs without a caller.

use crate::outcome;
use rmcp::model::CallToolResult;
use std::ffi::OsString;

/// The environment variable that says who calls.
pub const AGENT_VAR: &str = "KIOKU_AGENT";

/// The refusal of the server itself for a call without a caller, or `None` when there is one.
#[must_use]
pub fn check(agent: Option<OsString>) -> Option<CallToolResult> {
    let named = agent
        .and_then(|value| value.into_string().ok())
        .is_some_and(|name| !name.is_empty());
    (!named).then(|| {
        outcome::refusal(
            "KIOKU_AGENT is not set; the program that launches this server must set it",
            "set KIOKU_AGENT in the environment of the program that launches kioku-mcp; the tool cannot set it",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_empty_caller_is_refused() {
        for agent in [None, Some(OsString::new())] {
            assert!(check(agent).is_some());
        }
        assert!(check(Some(OsString::from("bo"))).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_caller_that_is_not_utf8_is_refused() {
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(vec![0x66, 0xff, 0x6f]);
        assert!(check(Some(odd)).is_some());
    }
}
