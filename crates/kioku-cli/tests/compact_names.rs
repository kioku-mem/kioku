//! The names of the two new moments are exact: `session-start-compact` and `session-end` exist; `post-compact`, the names of
//! the events of the platform and the same words with another capital letter or separator do not, and are refused with
//! status 1, before the house is looked at, writing nothing, with the names that do exist behind.

#[path = "support/compact.rs"]
mod compacts;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use compacts::{COMPACT, END, compact_input, end_input, hook, reply};
use harness::TestResult;
use tasks::ready;

// the names that do not exist: status 1, nothing on the normal output, the first line says which, and the hints name the
// three that do; the house is not looked at.
#[test]
fn a_name_that_does_not_exist_is_refused_with_the_names_that_do() -> TestResult {
    let (sandbox, _) = ready()?;
    let before = compacts::outside_the_database(&sandbox)?;
    let bad = [
        "post-compact",
        "PostCompact",
        "SessionEnd",
        "session_end",
        "Session-End",
        "session-End",
        "sessionend",
        "session-start-Compact",
        "session-start_compact",
        "compact",
        "SessionStart",
        "session-start-compact-x",
    ];
    for word in bad {
        for home in [true, false] {
            let run = sandbox.kioku(&["hook", "claude-code", word]).agent("bo");
            let out = if home {
                run.run()?
            } else {
                run.no_home().dir(&sandbox.outside()).run()?
            };
            assert_eq!(out.code, 1, "{word}: {out:?}");
            assert!(out.stdout.is_empty(), "{word}: {out:?}");
            let mut lines = out.stderr.lines();
            assert_eq!(
                lines.next(),
                Some(format!("kioku: unknown event '{word}' for platform 'claude-code'").as_str())
            );
            let hints: Vec<&str> = lines.collect();
            assert!(
                !hints.is_empty() && hints.iter().all(|line| line.starts_with("hint: ")),
                "{out:?}"
            );
            let said = hints.join("\n");
            for name in ["session-start", "session-start-compact", "session-end"] {
                assert!(said.contains(name), "{word}: {said}");
            }
        }
    }
    let out = sandbox
        .kioku(&["hook", "claude-code", "post\nhint: fake"])
        .run()?;
    assert_eq!(out.code, 1);
    assert!(
        !out.stderr
            .lines()
            .any(|line| line.starts_with("hint: fake")),
        "{out:?}"
    );
    assert_eq!(compacts::outside_the_database(&sandbox)?, before);
    Ok(())
}

// the two moments exist, in this platform and not in another, and their form is two words and no option.
#[test]
fn the_new_moments_exist_and_keep_the_form_of_the_command() -> TestResult {
    let (sandbox, app) = ready()?;
    for (words, input) in [
        (COMPACT, compact_input(&app, "s1", "compact")),
        (END, end_input(&app, "s1", "other")),
    ] {
        let out = hook(&sandbox, &words, Some("bo"), None, &app, input.as_bytes())?;
        reply(&out)?;
        let mut extra = words.to_vec();
        extra.push("extra");
        let out = sandbox.kioku(&extra).run()?;
        assert_eq!(out.code, 1, "{out:?}");
        assert_eq!(
            out.stderr.lines().next(),
            Some("kioku: usage: kioku hook <platform> <event> [--agent <name>] [--home <folder>]")
        );
        let mut bogus = words.to_vec();
        bogus.push("--bogus");
        let out = sandbox.kioku(&bogus).run()?;
        assert_eq!(out.code, 1, "{out:?}");
        assert_eq!(
            out.stderr.lines().next(),
            Some("kioku: unknown option --bogus")
        );
        let other = sandbox.kioku(&["hook", "zzplatform", words[2]]).run()?;
        assert_eq!(other.code, 1, "{other:?}");
        assert_eq!(
            other.stderr.lines().next(),
            Some("kioku: unknown platform 'zzplatform'")
        );
    }
    Ok(())
}
