//! The name of the moment and the form of the command `kioku hook claude-code stop`: a name that does not exist is
//! refused before anything is read, with the names that exist behind; the input and the record are not read for it; and
//! nothing is written. Also the shape of the answer: `{}` or the bounce, one line, only its fields, status 0.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::{Out, TestResult};
use stops::{World, dump, notice};

/// Runs `kioku hook <words>` as `bo` with a good input and checks the status, that nothing came out of the standard
/// output and that nothing was written.
fn refused(world: &World, code: i32, words: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    let before = dump(&world.sb)?;
    let rec = world.two_in_forge();
    std::fs::write(world.record_path(), rec.text())?;
    let input = world.input(&world.record_path()).to_string();
    let mut args = vec!["hook"];
    args.extend_from_slice(words);
    let out = world
        .sb
        .kioku(&args)
        .agent("bo")
        .stdin(input.as_bytes())
        .run()?;
    assert_eq!(out.code, code, "{words:?}: {out:?}");
    assert!(out.stdout.is_empty(), "{words:?}: {out:?}");
    assert_eq!(dump(&world.sb)?, before, "{words:?} wrote something");
    Ok(out)
}

fn first_line(out: &Out) -> &str {
    out.stderr.lines().next().unwrap_or_default()
}

// the moment is `stop`, exact: another capital letter, another separator, the name of the event of the platform and
// the empty word are moments that do not exist, with the names that do exist behind them.
#[test]
fn the_moment_is_stop_and_nothing_else_is() -> TestResult {
    let world = World::new()?;
    for word in [
        "Stop",
        "STOP",
        "stop-hook",
        "stop ",
        " stop",
        "stop_",
        "stops",
        "Stop-Hook",
        "",
    ] {
        let out = refused(&world, 1, &["claude-code", word])?;
        assert_eq!(
            first_line(&out),
            format!("kioku: unknown event '{word}' for platform 'claude-code'")
        );
        let hints: Vec<&str> = out.stderr.lines().skip(1).collect();
        assert!(
            !hints.is_empty() && hints.iter().all(|line| line.starts_with("hint: ")),
            "{out:?}"
        );
        let said = hints.join("\n");
        assert!(
            said.contains("stop") && said.contains("session-start"),
            "{out:?}"
        );
    }
    Ok(())
}

// an extra word or an option is a badly written command (status 1, because a platform may take a 2 for an order to stop)
// and a name that is judged is judged before the house.
#[test]
fn the_form_is_two_words_and_the_name_is_judged_before_the_house() -> TestResult {
    let world = World::new()?;
    let extra = refused(&world, 1, &["claude-code", "stop", "extra"])?;
    assert_eq!(
        first_line(&extra),
        "kioku: usage: kioku hook <platform> <event> [--agent <name>] [--home <folder>]"
    );
    let option = refused(&world, 1, &["claude-code", "stop", "--bogus"])?;
    assert_eq!(first_line(&option), "kioku: unknown option --bogus");
    let with_house = refused(&world, 1, &["claude-code", "Stop"])?;
    let without = world
        .sb
        .kioku(&["hook", "claude-code", "Stop"])
        .no_home()
        .dir(&world.outside())
        .run()?;
    assert_eq!(without.code, 1, "{without:?}");
    assert_eq!(without.stderr, with_house.stderr);
    Ok(())
}

// when it bounces the answer is one line that is one object with only `hookSpecificOutput` (the event `Stop` and the
// notice); when it does not it is `{}`; both end with status 0 and nothing on the errors.
#[test]
fn the_answer_is_an_empty_object_or_only_the_bounce() -> TestResult {
    let world = World::new()?;
    let before = dump(&world.sb)?;
    let text = notice(world.close(Some("bo"), &world.two_in_forge())?)?;
    assert!(text.starts_with("Before closing the turn: "));
    let mut quiet = world.rec();
    quiet
        .person("what do you think?")
        .bash("kioku show forge-1");
    let out = {
        std::fs::write(world.record_path(), quiet.text())?;
        world
            .sb
            .kioku(&stops::STOP)
            .agent("bo")
            .stdin(world.input(&world.record_path()).to_string().as_bytes())
            .run()?
    };
    assert_eq!(
        (out.code, out.stdout.as_str(), out.stderr.as_str()),
        (0, "{}\n", "")
    );
    assert_eq!(dump(&world.sb)?, before, "the moment wrote in the database");
    Ok(())
}

// the text names the drawer, what was written and the three ways to note it, and gives no path of the house.
#[test]
fn the_notice_names_the_drawer_the_files_and_the_ways_to_note_it() -> TestResult {
    let world = World::new()?;
    let text = notice(world.close(Some("bo"), &world.two_in_forge())?)?;
    for word in [
        "forge",
        "gate.rs",
        "hinge.rs",
        "kioku ladder",
        "kioku edit",
        "kioku move",
    ] {
        assert!(text.contains(word), "{word}: {text}");
    }
    assert!(
        !text.contains(&world.house().display().to_string()),
        "{text}"
    );
    assert!(!text.contains('/'), "a path in the notice: {text}");
    assert!(text.is_ascii(), "{text}");
    Ok(())
}
