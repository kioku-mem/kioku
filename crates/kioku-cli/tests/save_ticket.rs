//! The door of `kioku save` as the writing door: the stop shows the alike memories whole with the command that corrects each,
//! saving anyway takes the ticket that only the stop gives, loose memories pass the door too, and the library and the usage
//! say the new form.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/reader.rs"]
mod reader;
#[path = "support/saves.rs"]
mod saves;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use saves::{everything, save, saved, stopped, w};
use std::path::Path;
use tasks::{open, ready, run, text};

const FIRST: (&str, &str) = (
    "Corrected invoices go out",
    "Corrected invoices go out every month",
);
const ALIKE: (&str, &str) = (
    "Corrected invoice goes out",
    "The corrected invoice goes out every month",
);

/// The ticket of the last line of a stop.
fn ticket(out: &Out) -> String {
    out.stdout
        .lines()
        .last()
        .and_then(|line| {
            line.strip_prefix("if it is another matter, repeat the command with --new ")
        })
        .unwrap_or_default()
        .to_owned()
}

fn loose(
    sandbox: &Sandbox,
    flags: &[&str],
    title: &str,
    body: &str,
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut args = vec!["save", "--kind", "lesson"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--", title, body]);
    run(sandbox, "ana", &args)
}

// the stop shows each alike memory whole: its header, its body quoted up to 1500 letters and a line that says where it was
// cut, and under it the exact command that corrects it.
#[test]
fn the_stop_shows_the_alike_memories_whole_with_the_command_that_corrects_each() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let long = "y".repeat(1600);
    let body = format!("{}\nsecond line\n{long}", FIRST.1);
    let first = saved(&sandbox, "ana", &task, &[], FIRST.0, &body)?;
    let day = text(
        &sandbox,
        &format!("SELECT substr(created_at, 1, 10) FROM memory WHERE id = {first}"),
    )?;
    let out = stopped(&sandbox, "ana", &task, ALIKE.0, ALIKE.1)?;
    let kept = long
        .get(..1500 - FIRST.1.len() - "\nsecond line\n".len())
        .unwrap_or_default();
    assert_eq!(
        out.stdout,
        format!(
            "stopped before saving in {task} | these current memories look alike\n  does it correct #{first}? | yours | {day} | {}\n  > {}\n  > second line\n  > {kept}\n  > ... cut at 1500 letters; read it whole with kioku show {first}\n  correct it with: kioku supersede {first} --reason \"<what changed>\" -- \"<title>\" \"<text>\"\nif it is another matter, repeat the command with --new {}\n",
            FIRST.0,
            FIRST.1,
            ticket(&out)
        )
    );
    Ok(())
}

// the stop gives a ticket, the same each time; `--new` with it saves that command. `--new` with no value, a wrong ticket, the
// ticket of another text or a ticket where the command would not stop is a badly written command that says where the ticket
// comes from, and writes nothing.
#[test]
fn saving_anyway_takes_the_ticket_of_the_stop() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    let given = ticket(&stopped(&sandbox, "ana", &task, ALIKE.0, ALIKE.1)?);
    assert!(!given.is_empty());
    assert_eq!(
        ticket(&stopped(&sandbox, "ana", &task, ALIKE.0, ALIKE.1)?),
        given
    );
    let before = everything(&sandbox)?;
    let other = format!("{} again", ALIKE.0);
    for (flags, title, body) in [
        (vec!["--new"], ALIKE.0, ALIKE.1),
        (vec!["--new", "0123456789"], ALIKE.0, ALIKE.1),
        (vec!["--new", given.as_str()], other.as_str(), ALIKE.1),
        (
            vec!["--new", given.as_str()],
            "Template of the report",
            "It lives in the templates folder",
        ),
    ] {
        let out = save(&sandbox, "ana", &task, &flags, title, body)?;
        assert_eq!(out.code, 2, "{flags:?} {title}: {out:?}");
        assert!(
            out.stderr.contains("the ticket comes from the stop"),
            "{flags:?} {title}: {out:?}"
        );
        assert_eq!(everything(&sandbox)?, before, "{flags:?} {title}");
    }
    let tail = run(
        &sandbox,
        "ana",
        &[
            "save", "--task", &task, "--kind", "lesson", ALIKE.0, ALIKE.1, "--new",
        ],
    )?;
    assert_eq!(tail.code, 2, "{tail:?}");
    assert!(
        tail.stderr.contains("the ticket comes from the stop"),
        "{tail:?}"
    );
    let second = saved(&sandbox, "ana", &task, &["--new", &given], ALIKE.0, ALIKE.1)?;
    assert_eq!(second, 2);
    Ok(())
}

// a memory saved without `--task` is compared with the current memories of its drawer at the floor of the drawer (7 of 10):
// below the floor it passes, at the floor it stops with code 4 and the ticket, and `--new <ticket>` saves it without a task.
#[test]
fn a_loose_memory_passes_the_door() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let first = loose(&sandbox, &[], "lq01", &w("lq", 2, 10))?;
    assert_eq!(first.code, 0, "{first:?}");
    let below = loose(
        &sandbox,
        &[],
        "lq01",
        &format!("{} {}", w("lq", 2, 6), w("lz", 1, 4)),
    )?;
    assert_eq!(below.code, 0, "{below:?}");
    let before = everything(&sandbox)?;
    let body = format!("{} {}", w("lq", 2, 7), w("lz", 5, 7));
    let stop = loose(&sandbox, &[], "lq01", &body)?;
    assert_eq!(stop.code, 4, "{stop:?}");
    assert!(
        stop.stdout.starts_with(
            "stopped before saving loose in drawer home | these current memories look alike\n"
        ),
        "{stop:?}"
    );
    assert_eq!(everything(&sandbox)?, before);
    let anyway = loose(&sandbox, &["--new", &ticket(&stop)], "lq01", &body)?;
    assert_eq!(anyway.code, 0, "{anyway:?}");
    assert!(
        anyway
            .stdout
            .starts_with("saved #3 | drawer home | loose |"),
        "{anyway:?}"
    );
    Ok(())
}

// the library and the usage that `save` prints say that `--new` takes the ticket, and `admin wire-text` is gone from both.
#[test]
fn the_library_and_the_usage_say_the_new_forms() -> TestResult {
    let (sandbox, _) = ready()?;
    let form = "kioku save [--drawer <id>] [--task <task>] [--new <ticket>] --kind <kind> [--thing <name>[:<kind>]]... <title> <body>";
    let out = run(
        &sandbox,
        "ana",
        &["save", "--kind", "lesson", "Only a title"],
    )?;
    assert_eq!(out.code, 2, "{out:?}");
    assert_eq!(out.stderr, format!("kioku: usage: {form}\n"), "{out:?}");
    let summary = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/summary.md"),
    )?;
    assert!(
        summary.contains("| `kioku save [--drawer <id> \\| --task <task>] [--new <ticket>] --kind <task\\|lesson\\|knowledge\\|decision>"),
        "the row of save in the summary of the commands"
    );
    let library = reader::library()?;
    assert!(
        !library.contains("admin wire-text"),
        "the README or the library still names admin wire-text"
    );
    let gone = sandbox
        .kioku(&["admin", "wire-text", "--all", "--yes"])
        .run()?;
    assert_eq!(gone.code, 2, "{gone:?}");
    Ok(())
}
