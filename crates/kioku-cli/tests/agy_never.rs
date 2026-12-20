//! `kioku hook antigravity` is never left without an answer: whatever the input and whatever the environment, a moment
//! that exists exits with 0, writes nothing on the errors, and answers one line of JSON of the form of its moment. In
//! `pre-tool-use` the safe answer is `allow`, because the platform blocks the command otherwise.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{injected, is_allow, is_empty, line};
use harness::{Out, Sandbox, TestResult, not_unicode};
use std::ffi::OsString;
use tasks::ready;

/// Inputs that a good platform would not send.
fn inputs() -> Vec<Vec<u8>> {
    let nested = "[".repeat(200_000);
    let wide = format!("{{\"a\":{}}}", "1,".repeat(100_000));
    vec![
        Vec::new(),
        b"garbage".to_vec(),
        b"[]".to_vec(),
        b"null".to_vec(),
        b"{".to_vec(),
        b"{\"cwd\":".to_vec(),
        b"\xff\xfe\x00\x80".to_vec(),
        b"\xef\xbb\xbf{\"cwd\":\"/tmp\"}".to_vec(),
        b"{\"conversationId\":5,\"cwd\":[1],\"toolCall\":7,\"transcriptPath\":{}}".to_vec(),
        b"{\"toolCall\":{\"name\":\"run_command\",\"args\":{\"CommandLine\":null}}}".to_vec(),
        b"{\"toolCall\":{\"name\":\"run_command\",\"args\":[\"kioku session show\"]}}".to_vec(),
        nested.into_bytes(),
        wide.into_bytes(),
    ]
}

/// Where the program runs: the house (or none) and who calls (or nobody).
struct Env {
    home: bool,
    agent: Option<OsString>,
}

fn run(
    sandbox: &Sandbox,
    moment: &str,
    env: &Env,
    input: &[u8],
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut run = sandbox
        .kioku(&["hook", "antigravity", moment])
        .dir(&sandbox.outside())
        .stdin(input);
    if !env.home {
        run = run.no_home();
    }
    if let Some(name) = &env.agent {
        run = run.agent_os(name.clone());
    }
    run.run()
}

// every moment, every input and every environment: status 0, nothing on the errors, one line of the form of the moment.
#[test]
fn no_input_and_no_environment_leave_a_moment_without_an_answer() -> TestResult {
    let (sandbox, _) = ready()?;
    let envs = [
        Env {
            home: true,
            agent: Some("bo".into()),
        },
        Env {
            home: false,
            agent: Some("bo".into()),
        },
        Env {
            home: true,
            agent: None,
        },
        Env {
            home: true,
            agent: Some("zq9".into()),
        },
        Env {
            home: true,
            agent: Some(not_unicode()),
        },
        Env {
            home: false,
            agent: None,
        },
    ];
    for input in inputs() {
        for env in &envs {
            let shown =
                String::from_utf8_lossy(&input.iter().copied().take(30).collect::<Vec<u8>>())
                    .into_owned();
            let out = run(&sandbox, "pre-tool-use", env, &input)?;
            assert!(is_allow(&out)?, "pre-tool-use {shown:?}: {out:?}");
            let out = run(&sandbox, "pre-invocation", env, &input)?;
            assert!(is_empty(&out)?, "pre-invocation {shown:?}: {out:?}");
            let out = run(&sandbox, "stop", env, &input)?;
            assert!(is_empty(&out)?, "stop {shown:?}: {out:?}");
            let out = run(&sandbox, "session-start", env, &input)?;
            let (text, _) = injected(&out)?;
            assert!(text.starts_with("Kioku"), "session-start {shown:?}: {text}");
            assert!(text.is_ascii(), "{shown:?}: {text}");
        }
    }
    Ok(())
}

// a normal run writes nothing on the errors and the answer has only the fields of its moment.
#[test]
fn a_good_run_is_quiet_and_has_only_its_fields() -> TestResult {
    let (sandbox, app) = ready()?;
    let env = Env {
        home: true,
        agent: Some("bo".into()),
    };
    let input = agy::tool_input(Some(agy::CHAT), "ls -la");
    let out = run(&sandbox, "pre-tool-use", &env, input.as_bytes())?;
    assert!(is_allow(&out)?, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let input = agy::chat_input("SessionStart", &app, agy::CHAT, "");
    let out = run(&sandbox, "session-start", &env, input.as_bytes())?;
    let value = line(&out)?;
    let object = value.as_object().ok_or("an object")?;
    assert_eq!(object.keys().collect::<Vec<_>>(), ["injectSteps"]);
    assert!(out.stderr.is_empty(), "{out:?}");
    Ok(())
}
