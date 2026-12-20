//! `kioku hook antigravity pre-tool-use` and the veto: an order of Kioku that writes a text that the caller dictates is
//! vetoed when the shell would change that text (a `$` that starts an expansion, or a backtick) before Kioku got it, and
//! the veto says how to pass the text. What the shell would not change, what is not an order that writes, and what is not
//! read (`bash -c`, `ssh`) go through.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{CHAT, decide};
use harness::TestResult;
use serde_json::{Value, json};
use tasks::ready;

fn is_vetoed(answer: &Value) -> bool {
    let keys: Vec<&String> = answer
        .as_object()
        .map_or_else(Vec::new, |o| o.keys().collect());
    answer["decision"] == "deny" && keys.len() == 2 && answer["reason"].is_string()
}

fn session_line(session: &str, command: &str) -> String {
    if cfg!(windows) {
        format!("$env:KIOKU_SESSION = '{session}'\n{command}")
    } else {
        format!("export KIOKU_SESSION={session}\n{command}")
    }
}

/// Whether the answer lets the order run: as it is, or with the session put in front (set for an order of the session,
/// given when the shell has none for any other order).
fn passes(answer: &Value, command: &str) -> bool {
    let plain = *answer == json!({"decision": "allow"});
    let prefix = if cfg!(windows) {
        "$env:KIOKU_SESSION = '"
    } else {
        "export KIOKU_SESSION="
    };
    let given = if cfg!(windows) {
        "if (-not $env:KIOKU_SESSION) { $env:KIOKU_SESSION = '"
    } else {
        "[ -n \"${KIOKU_SESSION:-}\" ] || export KIOKU_SESSION='"
    };
    let carried = answer["decision"] == "allow"
        && answer
            .pointer("/overwrite/CommandLine")
            .and_then(Value::as_str)
            .is_some_and(|line| {
                let start = if command.contains("kioku session") {
                    prefix
                } else {
                    given
                };
                line.ends_with(command) && line.starts_with(start)
            });
    plain || carried
}

fn why(answer: &Value) -> String {
    answer["reason"].as_str().unwrap_or_default().to_owned()
}

/// Every order that writes a text, with a `$200` in it.
const ORDERS: [&str; 16] = [
    "kioku save --drawer app --kind lesson \"T\" \"cost $200\"",
    "kioku supersede 12 --reason \"cost $200\" -- \"Title\" \"body\"",
    "kioku jot \"cost $200\"",
    "kioku note app-lrbh \"cost $200\"",
    "kioku open --why \"cost $200\" 'Title'",
    "kioku edit app-lrbh --description \"cost $200\"",
    "kioku describe app \"cost $200\"",
    "kioku close app-lrbh --done --proof \"cost $200\" --reason x",
    "kioku park app-lrbh --note \"cost $200\"",
    "kioku reopen app-lrbh --why \"cost $200\"",
    "kioku move app-lrbh --why \"cost $200\"",
    "kioku session agree breve \"cost $200\"",
    "kioku session pending rev \"cost $200\"",
    "kioku stuck app-lrbh --missing \"cost $200\"",
    "kioku dispute 4 --against 5 --why \"cost $200\"",
    "kioku wire 4 --thing \"Pottery Kiln:machine\" --alias \"cost $200\"",
];

// each order of the list is vetoed with the double quotes, with no session in the chat, and the veto says how to pass the
// text: between single quotes, or through the input with `-` and a heredoc whose delimiter is quoted.
#[test]
fn each_order_that_writes_a_text_is_vetoed() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in ORDERS {
        for conversation in [Some(CHAT), None] {
            let answer = decide(&sandbox, conversation, command)?;
            assert!(is_vetoed(&answer), "{command}: {answer}");
            let text = why(&answer);
            assert!(text.contains("single quotes"), "{text}");
            assert!(text.contains("<<'END'"), "{text}");
            assert!(text.is_ascii() && !text.contains('\n'), "{text}");
        }
        let quoted = command.replace("\"cost $200\"", "'cost $200'");
        let answer = decide(&sandbox, Some(CHAT), &quoted)?;
        assert!(passes(&answer, &quoted), "{quoted}: {answer}");
    }
    Ok(())
}

// the shapes that are vetoed: each character that starts an expansion, with and without quotes, a backtick, a `$( )` that
// reads a file, a here-string, a heredoc with no quotes in its delimiter, and what feeds the order through a pipe.
#[test]
fn what_the_shell_would_change_is_vetoed() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "kioku save --drawer app --kind lesson \"Price\" \"Ads ($200 a month)\"",
        "kioku save --drawer app --kind lesson \"Price\" \"Path ${HOME}/x\"",
        "kioku save --drawer app --kind lesson \"Price\" \"now: $(date)\"",
        "kioku supersede 12 --reason \"why\" -- \"Title\" \"read it with `kioku show 12` please\"",
        "kioku supersede 12 --reason \"the $2 fee\" -- \"Title\" \"body\"",
        "printf \"%s\" \"Ads ($200)\" | kioku save --drawer app --kind lesson \"Price\" -",
        "kioku save --drawer app --kind lesson \"Price\" - <<END\nAds ($200 a month)\nEND",
        "kioku save --drawer app --kind lesson \"Price\" - <<END\nread `kioku show 1`\nEND",
        "kioku save --drawer app --kind lesson \"Price\" - <<-END\n\tAds ($200)\n\tEND",
        "# it's a note\nkioku save --drawer app --kind lesson \"T\" \"Costs $200\"",
        "kioku save --drawer app --kind lesson \"T\" - <<<\"Costs $200\"",
        "kioku save --drawer app --kind lesson \"T\" - <<< \"Costs $200\"",
        "kioku \\\nsave --drawer app --kind lesson \"T\" \"Costs $200\"",
        "kioku sa\\\nve --drawer app --kind lesson \"T\" \"Costs $200\"",
        "kioku \\\n save --drawer app --kind lesson \"T\" \"Costs $200\"",
        "kioku save --drawer app --kind lesson T Costs$200",
        "kioku save --drawer app --kind lesson T $HOME",
        "kioku save --drawer app --kind lesson T - <<<$HOME",
        "kioku save --drawer app --kind lesson \"T\" \"exit $? matters\"",
        "kioku save --drawer app --kind lesson \"T\" \"pid $$ matters\"",
        "kioku save --drawer app --kind lesson \"T\" \"args $@ x\"",
        "kioku save --drawer app --kind lesson \"T\" \"args $* x\"",
        "kioku save --drawer app --kind lesson \"T\" \"count $# x\"",
        "kioku save --drawer app --kind lesson \"T\" \"bang $! x\"",
        "kioku save --drawer app --kind lesson \"T\" \"flags $- x\"",
        "kioku save --drawer app --kind lesson \"T\" \"Use $HOME here\"",
        "kioku save --drawer app --kind lesson \"T\" \"x $_x y\"",
        "kioku save --drawer app --kind lesson T `date`",
        "kioku save --drawer app --kind lesson \"T\" \"run `date` now\"",
        "echo \"$HOME\" | cat | kioku save --drawer app --kind lesson \"T\" -",
        "cat <<EOF | kioku save --drawer app --kind lesson \"T\" -\nAds ($200)\nEOF",
        "kioku save --drawer app --kind lesson 'T' \"$(cat /tmp/body.txt)\"",
        "FOO=1 kioku save --drawer app --kind lesson \"T\" \"Costs $200\"",
        "env FOO=1 kioku save --drawer app --kind lesson \"T\" \"Costs $200\"",
        "/usr/local/bin/kioku save --drawer app --kind lesson \"T\" \"Costs $200\"",
        "ls && kioku save --drawer app --kind lesson \"T\" \"Costs $200\"",
        "ls\nkioku save --drawer app --kind lesson \"T\" \"Costs $200\"",
    ] {
        for conversation in [Some(CHAT), None] {
            let answer = decide(&sandbox, conversation, command)?;
            assert!(is_vetoed(&answer), "{command}: {answer}");
        }
    }
    Ok(())
}

// what the shell leaves as it is passes: single quotes, a heredoc with quotes in its delimiter, a `\$`, a `$` that starts
// nothing, `$'...'`, the `$` of another command of the line, of a comment or of what comes after in a pipe, a redirection
// of input, and what is not read.
#[test]
fn what_the_shell_leaves_alone_goes_through() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "kioku save --drawer app --kind lesson 'Price' 'Ads (\\$200 a month)'",
        "kioku save --drawer app --kind lesson 'Price' 'read `kioku show 1` please'",
        "kioku save --drawer app --kind lesson \"Price\" - <<'END'\nAds ($200 a month) and `ticks`\nEND",
        "kioku save --drawer app --kind lesson \"Price\" - <<\"END\"\nAds ($200 a month)\nEND",
        "kioku save --drawer app --kind lesson \"Price\" - <<\\END\nAds ($200 a month)\nEND",
        "kioku save --drawer app --kind lesson \"Price\" - <<END\nAds (\\$200 a month)\nEND",
        "printf '%s' 'Ads ($200)' | kioku save --drawer app --kind lesson \"Price\" -",
        "kioku save --drawer app --kind lesson \"Price\" \"Ads (5 dollars a month)\"",
        "kioku save --drawer app --kind lesson \"Price\" \"Costs 5$ in total\"",
        "kioku save --drawer app --kind lesson \"Price\" \"Costs $\"",
        "kioku save --drawer app --kind lesson \"Price\" \"Costs \\$200\"",
        "kioku save --drawer app --kind lesson Price Costs\\$200",
        "kioku supersede 12 --reason 'the \\$2 fee' -- 'Title' 'body'",
        "kioku save --drawer app --kind lesson 'T' - <<<'Costs \\$200'",
        "kioku save --drawer app --kind lesson 'T' - <<< $'Costs $200'",
        "kioku save --drawer app --kind lesson 'T' $'Costs $200'",
        "kioku jot 'cost $200'",
        "kioku save --drawer app --kind lesson \"T\" - < \"$HOME/body.txt\"",
        "cd \"$HOME/work\" && kioku save --drawer app --kind lesson 'T' 'plain'",
        "kioku save --drawer app --kind lesson 'T' 'plain' && git commit -m \"save $(date +%F)\"",
        "kioku save --drawer app --kind lesson 'T' 'plain' # costs \"$200\"",
        "# costs \"$200\"\nkioku save --drawer app --kind lesson 'T' 'plain'",
        "kioku save --drawer app --kind lesson 'T' 'plain' | tee \"$HOME/x.log\"",
        "echo kioku save \"$HOME\"",
        "grep -rn kioku save \"$HOME/docs\"",
        "bash -c 'kioku save --drawer a --kind k \"T\" \"a $b\"'",
        "sh -c 'kioku jot \"a $b\"'",
        "ssh host \"kioku save --drawer a --kind k T 'x $PWD'\"",
        "kioku search \"$200\" --all",
        "kioku show \"$HOME\"",
        "echo \"$HOME\" && ls \"$PWD\"",
        "kioku list --by \"$USER\" --all",
        "kioku session show \"$X\"",
    ] {
        let answer = decide(&sandbox, Some(CHAT), command)?;
        assert!(passes(&answer, command), "{command}: {answer}");
    }
    let session = decide(&sandbox, None, "kioku session agree breve 'cost $200'")?;
    assert_eq!(session, json!({"decision": "allow"}));
    Ok(())
}

// the veto comes before the rewrite: an order of the session that writes a text is vetoed, not rewritten.
#[test]
fn the_veto_comes_before_the_rewrite() -> TestResult {
    let (sandbox, _) = ready()?;
    let answer = decide(
        &sandbox,
        Some(CHAT),
        "kioku session agree breve \"cost $200\"",
    )?;
    assert!(is_vetoed(&answer), "{answer}");
    let answer = decide(
        &sandbox,
        Some(CHAT),
        "kioku session agree breve 'cost $200'",
    )?;
    assert_eq!(
        answer["overwrite"]["CommandLine"],
        session_line(
            "0efbad06-7d3e-4259-bdaf-301894b9056b",
            "kioku session agree breve 'cost $200'"
        )
    );
    Ok(())
}

// the veto does not look at the house, the agent or the base: it answers the same with none of them, and writes nothing.
#[test]
fn the_veto_needs_no_house_and_writes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let before = std::fs::read(sandbox.database())?;
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-tool-use"])
        .no_home()
        .dir(&sandbox.outside())
        .stdin(agy::tool_input(None, ORDERS.first().copied().unwrap_or_default()).as_bytes())
        .run()?;
    assert!(is_vetoed(&agy::line(&out)?), "{out:?}");
    assert_eq!(std::fs::read(sandbox.database())?, before);
    Ok(())
}

// `agree` and `pending` write a text only under `session`: the same word under another order of Kioku is a word like any
// other, and a line with a `$` in it goes through.
#[test]
fn agree_and_pending_write_a_text_only_under_session() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in [
        "kioku search agree \"$x\"",
        "kioku search pending \"cost $200\"",
        "kioku list agree \"$x\"",
        "kioku show pending \"$HOME\"",
        "kioku brief agree `date`",
    ] {
        for conversation in [Some(CHAT), None] {
            let answer = decide(&sandbox, conversation, command)?;
            assert!(!is_vetoed(&answer), "{command}: {answer}");
            assert!(passes(&answer, command), "{command}: {answer}");
        }
    }
    let under_session = decide(&sandbox, Some(CHAT), "kioku session agree k \"$x\"")?;
    assert!(is_vetoed(&under_session), "{under_session}");
    Ok(())
}
