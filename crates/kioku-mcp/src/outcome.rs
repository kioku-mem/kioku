//! What a call gives back: the text of the command and its status, or a refusal of the server itself.

use rmcp::model::{CallToolResult, ContentBlock};
use tokio::task::JoinError;

/// What the terminal said by its two outputs and the status it left with.
pub type Ran = (u8, Vec<u8>, Vec<u8>);

/// The text of the normal output and, behind it, the text of the error output, without changing a letter.
#[must_use]
pub fn joined(out: &[u8], err: &[u8]) -> String {
    let mut bytes = out.to_vec();
    bytes.extend_from_slice(err);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The result of a command that ran: its text, an error mark when the status is not 0 and, for a status that is not 0, a
/// second block that says it (`exit status <n>`, the only place that holds the status). It never carries structured
/// content: the platforms show the model that in place of the text.
#[must_use]
pub fn from_run(code: u8, out: &[u8], err: &[u8]) -> CallToolResult {
    let mut blocks = vec![ContentBlock::text(joined(out, err))];
    if code == 0 {
        CallToolResult::success(blocks)
    } else {
        blocks.push(ContentBlock::text(format!("exit status {code}")));
        CallToolResult::error(blocks)
    }
}

/// The refusal of the server itself: an error with one block of two lines, the cause and the hint, and no status.
#[must_use]
pub fn refusal(cause: &str, hint: &str) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(format!(
        "kioku-mcp: {cause}\nhint: {hint}\n"
    ))])
}

/// The result when the task that runs the command breaks: an error with a fixed line and no status.
#[must_use]
pub fn stopped() -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(
        "kioku-mcp: the command stopped unexpectedly\n",
    )])
}

/// Turns the end of the task that ran the command into a result.
#[must_use]
pub fn settle(done: Result<Ran, JoinError>) -> CallToolResult {
    match done {
        Ok((code, out, err)) => from_run(code, &out, &err),
        Err(_) => stopped(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn texts(result: &CallToolResult) -> Vec<String> {
        let value: Value = serde_json::to_value(result).unwrap_or_default();
        value
            .get("content")
            .and_then(Value::as_array)
            .map_or_default(|blocks| {
                blocks
                    .iter()
                    .filter_map(|b| b.get("text").and_then(Value::as_str).map(str::to_owned))
                    .collect()
            })
    }

    #[test]
    fn the_normal_output_comes_first_and_the_error_output_behind_it_untouched() {
        assert_eq!(
            joined(b"out line\n", b"kioku: err line\n"),
            "out line\nkioku: err line\n"
        );
        assert_eq!(joined(b"", b""), "");
        assert_eq!(joined(b"no break", b"\n\n"), "no break\n\n");
    }

    #[test]
    fn a_status_that_is_not_0_adds_an_error_mark_and_a_second_block_and_no_structured_content() {
        let good = from_run(0, b"fine\n", b"");
        assert_eq!(texts(&good), vec!["fine\n".to_owned()]);
        assert_eq!(good.is_error, Some(false));
        assert_eq!(good.structured_content, None);
        for code in [1_u8, 2, 3, 4] {
            let failed = from_run(code, b"not closed\n", b"kioku: more\n");
            assert_eq!(
                texts(&failed),
                vec![
                    "not closed\nkioku: more\n".to_owned(),
                    format!("exit status {code}")
                ]
            );
            assert_eq!(failed.is_error, Some(true));
            assert_eq!(failed.structured_content, None);
        }
        let sent: Value = serde_json::to_value(&good).unwrap_or_default();
        assert!(sent.get("structuredContent").is_none_or(Value::is_null));
    }

    #[test]
    fn a_refusal_has_two_lines_and_no_status() {
        let refused = refusal("a cause", "a way");
        assert_eq!(
            texts(&refused),
            vec!["kioku-mcp: a cause\nhint: a way\n".to_owned()]
        );
        assert_eq!(refused.is_error, Some(true));
        assert_eq!(refused.structured_content, None);
    }

    #[test]
    fn a_broken_task_comes_back_as_a_fixed_error_without_status() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let broken = runtime.block_on(async {
            tokio::task::spawn_blocking(|| -> Ran {
                std::panic::resume_unwind(Box::new("broken on purpose"))
            })
            .await
        });
        let settled = settle(broken);
        assert_eq!(
            texts(&settled),
            vec!["kioku-mcp: the command stopped unexpectedly\n".to_owned()]
        );
        assert_eq!(settled.is_error, Some(true));
        assert_eq!(settled.structured_content, None);
    }
}
