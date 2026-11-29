//! What the hook says when the opening does not come: a house that does not answer gets one fixed text for the model and
//! the line of `kioku brief` for the person; any other failure says to the model that the session goes without the opening
//! and with which code, and gives the cause only to the person. The status is always 0 and the errors stay empty.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use hooks::{NO_ANSWER, START, reply, start_input};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::Path;
use tasks::ready;

/// Words that an order to the model would start with.
const ORDERS: [&str; 9] = [
    "Tell ", "tell ", "Do not ", "do not ", "Don't", "Please", "You must", "you must", "Never ",
];

/// What the model reads when the opening failed with `code`.
fn failed_text(how: &str) -> String {
    format!(
        "Kioku could not prepare the opening ({how}): this session runs without the opening of the memory, and the owner of the house does not know yet. Kioku may still answer: `kioku search <words>` and `kioku list` work even when the opening failed."
    )
}

/// Where a run happens: the value of `KIOKU_HOME` (none when it is not set) and the folder.
struct Spot<'a> {
    home: Option<&'a str>,
    dir: &'a Path,
}

/// Runs `args` as `agent` in the spot, with `input` on the standard input.
fn go(
    sandbox: &Sandbox,
    spot: &Spot<'_>,
    agent: Option<OsString>,
    args: &[&str],
    input: &[u8],
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut run = sandbox.kioku(args).dir(spot.dir).stdin(input);
    run = match spot.home {
        None => run.no_home(),
        Some(home) => run.home_var(home),
    };
    match agent {
        Some(name) => run.agent_os(name).run(),
        None => run.run(),
    }
}

fn no_control_byte(out: &Out) {
    let body = out.stdout.strip_suffix('\n').unwrap_or(&out.stdout);
    assert!(
        body.bytes().all(|byte| byte >= 0x20 && byte != 0x7f),
        "a control byte in {out:?}"
    );
}

// a house that does not answer: the model always reads the same fixed text and the person reads the line of the brief.
#[test]
fn a_house_that_does_not_answer_is_said_with_one_fixed_text() -> TestResult {
    let (sandbox, _) = ready()?;
    let root = sandbox.root().to_path_buf();
    let bare = root.join("bare");
    let broken = root.join("broken");
    let empty = root.join("empty");
    let foreign = root.join("foreign");
    std::fs::create_dir_all(bare.as_path())?;
    for dir in [&broken, &empty, &foreign] {
        std::fs::create_dir_all(dir.join(".kioku"))?;
    }
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database, only text long enough to look like a file",
    )?;
    std::fs::write(empty.join(".kioku").join("kioku.db"), "")?;
    rusqlite::Connection::open(foreign.join(".kioku").join("kioku.db"))?
        .execute_batch("CREATE TABLE x(a)")?;
    let outside = sandbox.outside();
    let hostile = format!("{}/ho\nstil\u{1b}[31mx", root.display());
    let cases: Vec<(Option<String>, &Path)> = vec![
        (None, &outside),
        (Some(root.join("not-there").display().to_string()), &outside),
        (Some(bare.display().to_string()), &bare),
        (Some(broken.display().to_string()), &broken),
        (Some(empty.display().to_string()), &empty),
        (Some(foreign.display().to_string()), &foreign),
        (Some(String::new()), &outside),
        (Some(hostile), &outside),
    ];
    for (home, dir) in &cases {
        let spot = Spot {
            home: home.as_deref(),
            dir,
        };
        let brief = go(&sandbox, &spot, Some("bo".into()), &["brief"], b"")?;
        assert_eq!(brief.code, 3, "{home:?}: {brief:?}");
        let line = brief.stdout.trim_end_matches('\n');
        let out = go(
            &sandbox,
            &spot,
            Some("bo".into()),
            &START,
            start_input(dir).as_bytes(),
        )?;
        let answer = reply(&out)?;
        assert_eq!(answer.context, NO_ANSWER, "{home:?}");
        assert_eq!(
            answer.message.as_deref(),
            Some(
                format!("Kioku does not answer, so this session goes without memory: {line}")
                    .as_str()
            ),
            "{home:?}"
        );
        no_control_byte(&out);
        for bad in ["KIOKU_HOME", "|", "/"] {
            assert!(!answer.context.contains(bad), "{bad}: {}", answer.context);
        }
    }
    Ok(())
}

// the fixed texts say facts: no order to the model, nothing from the cause, and the words the model needs.
#[test]
fn the_texts_for_the_model_are_facts_and_not_orders() {
    for text in [
        NO_ANSWER.to_owned(),
        failed_text("it failed with code 2"),
        failed_text("the hook itself failed"),
    ] {
        for order in ORDERS {
            assert!(!text.contains(order), "{order}: {text}");
        }
        assert!(text.contains("owner of the house"), "{text}");
        assert!(text.is_ascii(), "{text}");
    }
    assert!(NO_ANSWER.starts_with("Kioku does not answer: this session runs without memory"));
    assert!(NO_ANSWER.contains("cannot be known"));
}

// any other failure of the opening: the model reads that the session goes without it, with the code; only the person
// reads the cause, which is not memory and is not given to the model.
#[test]
fn any_other_failure_gives_the_code_to_the_model_and_the_cause_to_the_person() -> TestResult {
    let (sandbox, app) = ready()?;
    let house = sandbox.house();
    let spot = Spot {
        home: Some(house.to_str().ok_or("path")?),
        dir: &app,
    };
    let input = start_input(&app);
    let cases: Vec<(Option<OsString>, &str)> = vec![
        (None, "KIOKU_AGENT"),
        (Some("zq9".into()), "zq9"),
        (Some(OsString::from_vec(vec![0xff])), "UTF-8"),
        (Some(OsString::new()), "empty"),
    ];
    for (agent, cause) in cases {
        let brief = go(&sandbox, &spot, agent.clone(), &["brief"], b"")?;
        assert!(![0, 3].contains(&brief.code), "{brief:?}");
        let first = brief.stderr.lines().next().ok_or("a line")?;
        let out = go(&sandbox, &spot, agent, &START, input.as_bytes())?;
        let answer = reply(&out)?;
        let code = brief.code;
        assert_eq!(
            answer.context,
            failed_text(&format!("it failed with code {code}"))
        );
        assert_eq!(
            answer.message,
            Some(format!(
                "Kioku could not prepare the opening (code {code}): {first}"
            ))
        );
        assert!(
            answer
                .message
                .as_deref()
                .is_some_and(|text| text.contains(cause)),
            "{cause}"
        );
        assert!(
            !answer.context.contains(cause),
            "{cause}: {}",
            answer.context
        );
        no_control_byte(&out);
    }
    Ok(())
}

// a caller that the house knows still gets the opening whole after those failures.
#[test]
fn a_good_caller_still_gets_the_opening() -> TestResult {
    let (sandbox, app) = ready()?;
    let out = hooks::hook(&sandbox, Some("bo"), &app, start_input(&app).as_bytes())?;
    let answer = reply(&out)?;
    assert!(answer.message.is_none(), "{out:?}");
    assert!(
        answer.context.starts_with("kioku ok | "),
        "{}",
        answer.context
    );
    Ok(())
}
