//! What the command-line reader says when it refuses a command line: an option that no command knows, an option
//! whose value is missing and an option that takes no value but gets one. The first line is the one it always had;
//! behind it come lines that start with `hint: ` and say what to do. They are fixed texts: nothing of what the
//! caller typed comes back, and nothing is written.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/reader.rs"]
mod reader;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use reader::{
    CALLERS, check_extra_way, check_missing_way, check_unknown_way, refusal, run_as, tree,
};
use tasks::ready;

// a long option, a short one, one with a value stuck to it, a cluster, one before the command, one with no command
// and the two that people try first: the first line is the old one and a way follows, whoever calls.
#[test]
fn an_unknown_option_says_where_the_usage_is_and_how_to_write_a_dash() -> TestResult {
    let (sandbox, _) = ready()?;
    let cases: [(&[&str], &str, Option<&str>); 11] = [
        (&["list", "--bogus"], "--bogus", Some("bogus")),
        (&["--bogus"], "--bogus", Some("bogus")),
        (&["--bogus", "list"], "--bogus", Some("bogus")),
        (&["list", "--bogus=1"], "--bogus", Some("bogus")),
        (&["list", "-x"], "-x", Some("-x")),
        (&["-x"], "-x", Some("-x")),
        (&["list", "-abc"], "-a", None),
        (&["--help"], "--help", None),
        (&["-h"], "-h", None),
        (&["list", "--help"], "--help", None),
        (
            &["open", "--why", "x", "--nope", "A title"],
            "--nope",
            Some("nope"),
        ),
    ];
    for (args, name, typed) in cases {
        for caller in CALLERS {
            let before = tree(sandbox.root())?;
            let out = run_as(&sandbox, caller, args)?;
            let hints = refusal(&out, &format!("kioku: unknown option {name}"));
            check_unknown_way(&hints, typed, &out);
            assert_eq!(tree(sandbox.root())?, before, "{args:?} left something");
        }
    }
    Ok(())
}

// the way is the same text for every option and every command; the option that is read first rules.
#[test]
fn the_way_of_an_unknown_option_is_one_text_and_the_first_option_rules() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = run_as(&sandbox, CALLERS[0], &["list", "--bogus"])?;
    let other = run_as(&sandbox, CALLERS[1], &["show", "-q"])?;
    let both = run_as(
        &sandbox,
        CALLERS[0],
        &["list", "--all", "--bogus", "--other"],
    )?;
    let known_first = run_as(&sandbox, CALLERS[0], &["list", "--bogus", "--all=1"])?;
    let way = |text: &str| text.lines().skip(1).collect::<Vec<_>>().join("\n");
    assert_eq!(
        way(&first.stderr),
        way(&other.stderr),
        "{first:?} {other:?}"
    );
    assert_eq!(way(&first.stderr), way(&both.stderr), "{first:?} {both:?}");
    assert_eq!(
        known_first.stderr.lines().next(),
        Some("kioku: unknown option --bogus"),
        "{known_first:?}"
    );
    let unexpected = run_as(&sandbox, CALLERS[0], &["list", "--all=1", "--bogus"])?;
    assert_eq!(
        unexpected.stderr.lines().next(),
        Some("kioku: unexpected argument for option '--all': \"1\""),
        "{unexpected:?}"
    );
    Ok(())
}

// what the caller typed is data: a line break or an escape in the name does not make another line or another hint,
// leaves no control byte and the way is the one of a plain name.
#[test]
fn a_hostile_option_name_does_not_make_another_line_or_a_control_byte() -> TestResult {
    let (sandbox, _) = ready()?;
    let plain = run_as(&sandbox, CALLERS[0], &["list", "--bogus"])?;
    let plain_way: Vec<&str> = plain.stderr.lines().skip(1).collect();
    assert!(!plain_way.is_empty(), "{plain:?}");
    for name in [
        "--bo\nhint: fake",
        "--bo\x1b[31mgus",
        "--bo\rgus",
        "--bo\tgus",
        "-\n",
        "-\x1b",
    ] {
        let out = run_as(&sandbox, CALLERS[0], &["list", name])?;
        assert_eq!(out.code, 2, "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        let lines: Vec<&str> = out.stderr.lines().collect();
        assert!(
            lines
                .first()
                .is_some_and(|line| line.starts_with("kioku: unknown option ")),
            "{out:?}"
        );
        assert_eq!(lines.get(1..), Some(plain_way.as_slice()), "{out:?}");
        assert!(
            out.stderr
                .bytes()
                .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
            "{out:?}"
        );
        assert!(
            lines.iter().all(|line| !line.starts_with("hint: fake")),
            "{out:?}"
        );
    }
    Ok(())
}

// a value that is missing: the line of before and the way to give it, for a long option at the end, at the start,
// with nothing else, after other options and in a command that has its own words.
#[test]
fn a_missing_value_says_how_to_give_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let cases: [(&[&str], &str); 7] = [
        (&["list", "--drawer"], "drawer"),
        (&["--drawer"], "drawer"),
        (&["--all", "--drawer"], "drawer"),
        (&["close", "home-aaaa", "--reason"], "reason"),
        (&["open", "--why"], "why"),
        (&["open", "--area"], "area"),
        (&["admin", "relocate", "--undo"], "undo"),
    ];
    for (args, option) in cases {
        for caller in CALLERS {
            let before = tree(sandbox.root())?;
            let out = run_as(&sandbox, caller, args)?;
            let hints = refusal(
                &out,
                &format!("kioku: missing argument for option '--{option}'"),
            );
            check_missing_way(&hints, option, &out);
            assert_eq!(tree(sandbox.root())?, before, "{args:?} left something");
        }
    }
    Ok(())
}

// the options that carry the number of a memory keep the hint about the hash and gain the way to give a value.
#[test]
fn the_options_with_a_number_keep_the_hash_hint_and_gain_the_way() -> TestResult {
    let (sandbox, _) = ready()?;
    let cases: [(&[&str], &str); 4] = [
        (
            &["close", "home-aaaa", "--done", "--reason", "x", "--proof"],
            "proof",
        ),
        (&["open", "--why", "x", "A title", "--decision"], "decision"),
        (
            &["edit", "home-aaaa", "--reason", "x", "--decision"],
            "decision",
        ),
        (&["supersede", "1", "--reason", "x", "--merge"], "merge"),
    ];
    for (args, option) in cases {
        let out = run_as(&sandbox, CALLERS[0], args)?;
        let hints = refusal(
            &out,
            &format!("kioku: missing argument for option '--{option}'"),
        );
        check_missing_way(&hints, option, &out);
        assert!(
            hints
                .iter()
                .any(|line| line.starts_with("hint: in a terminal # starts a comment")),
            "{out:?}"
        );
        assert!(hints.len() >= 2, "the hash hint and the way: {out:?}");
    }
    Ok(())
}

// a value that starts with a dash is a value, and a value stuck with an equals sign still works: the way does not
// get in where nothing is refused.
#[test]
fn a_dash_value_and_an_equals_value_still_work() -> TestResult {
    let (sandbox, _) = ready()?;
    let dash = run_as(&sandbox, CALLERS[0], &["list", "--drawer", "--all"])?;
    assert!(!dash.stderr.contains("missing argument"), "{dash:?}");
    assert!(!dash.stderr.contains("hint: --drawer <"), "{dash:?}");
    let stuck = run_as(&sandbox, CALLERS[0], &["list", "--drawer=app"])?;
    assert_eq!(stuck.code, 0, "{stuck:?}");
    assert!(stuck.stderr.is_empty(), "{stuck:?}");
    let ended = run_as(
        &sandbox,
        CALLERS[0],
        &["save", "--kind", "lesson", "--", "--bogus", "body"],
    )?;
    assert_eq!(ended.code, 0, "{ended:?}");
    Ok(())
}

// a value that is not wanted: the line of before, with the value as it was escaped, and the way names the option
// alone and says it takes no value, without the equals sign and without the value.
#[test]
fn a_value_that_is_not_wanted_says_the_option_takes_none() -> TestResult {
    let (sandbox, _) = ready()?;
    let cases: [(&[&str], &str, &str); 6] = [
        (&["list", "--all=1"], "all", "\"1\""),
        (&["--version=1"], "version", "\"1\""),
        (&["list", "--all="], "all", "\"\""),
        (&["--all=zzvalue", "list"], "all", "\"zzvalue\""),
        (&["close", "x", "--yes=maybe"], "yes", "\"maybe\""),
        (&["admin", "common", "--remove=1"], "remove", "\"1\""),
    ];
    for (args, option, shown) in cases {
        for caller in CALLERS {
            let before = tree(sandbox.root())?;
            let out = run_as(&sandbox, caller, args)?;
            let hints = refusal(
                &out,
                &format!("kioku: unexpected argument for option '--{option}': {shown}"),
            );
            check_extra_way(&hints, option, &out);
            let typed = shown.trim_matches('"');
            if typed.len() > 1 {
                assert!(!hints.join("\n").contains(typed), "{out:?}");
            }
            assert_eq!(tree(sandbox.root())?, before, "{args:?} left something");
        }
    }
    Ok(())
}

// a value with a line break or an escape is escaped in the first line and does not come back in the way.
#[test]
fn a_hostile_value_that_is_not_wanted_makes_no_other_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let plain = run_as(&sandbox, CALLERS[0], &["list", "--all=1"])?;
    let plain_way: Vec<&str> = plain.stderr.lines().skip(1).collect();
    assert!(!plain_way.is_empty(), "{plain:?}");
    for value in ["a\nhint: fake", "a\x1b[31mb", "a\rb"] {
        let arg = format!("--all={value}");
        let out = run_as(&sandbox, CALLERS[0], &["list", &arg])?;
        assert_eq!(out.code, 2, "{out:?}");
        let lines: Vec<&str> = out.stderr.lines().collect();
        assert!(
            lines.first().is_some_and(|line| {
                line.starts_with("kioku: unexpected argument for option '--all': ")
            }),
            "{out:?}"
        );
        assert_eq!(lines.get(1..), Some(plain_way.as_slice()), "{out:?}");
        assert!(
            out.stderr
                .bytes()
                .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
            "{out:?}"
        );
    }
    Ok(())
}

// the way tells the truth: every command it names between quotes is a command of the program, and running it says
// its usage line, does not end in another refusal of the reader and writes nothing.
#[test]
fn the_commands_that_the_way_names_exist_and_say_their_usage() -> TestResult {
    let (sandbox, _) = ready()?;
    let refused = run_as(&sandbox, CALLERS[0], &["list", "--bogus"])?;
    let mut named = 0;
    for line in refused.stderr.lines().skip(1) {
        for piece in line.split('`').skip(1).step_by(2) {
            let Some(words) = piece.strip_prefix("kioku ") else {
                continue;
            };
            named += 1;
            let words: Vec<&str> = words.split(' ').collect();
            let before = tree(sandbox.root())?;
            let out = run_as(&sandbox, CALLERS[0], &words)?;
            assert_eq!(out.code, 2, "{words:?} {out:?}");
            assert!(out.stderr.contains("usage: kioku "), "{words:?} {out:?}");
            for refusal in ["unknown option", "unknown command", "unexpected argument"] {
                assert!(!out.stderr.contains(refusal), "{words:?} {out:?}");
            }
            assert_eq!(tree(sandbox.root())?, before, "{words:?} wrote");
        }
    }
    assert!(named >= 1, "the way names no command: {refused:?}");
    Ok(())
}
