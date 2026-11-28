//! The door of `kioku save --task`: a memory that is alike to a current memory of the drawer stops with its own code,
//! asks whether it corrects it, shows the ways forward and writes nothing. `--new` skips the door. Floors, order and
//! the top of three are in `save_door_floors`.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/saves.rs"]
mod saves;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use saves::{everything, language, memory_lines, number, passes, save, saved, stopped};
use tasks::{count, open, ready, run, said, text};

const FIRST: (&str, &str) = (
    "Corrected invoices go out",
    "Corrected invoices go out every month",
);
const ALIKE: (&str, &str) = (
    "Corrected invoice goes out",
    "The corrected invoice goes out every month",
);

fn day(sandbox: &harness::Sandbox, number: i64) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT substr(created_at, 1, 10) FROM memory WHERE id = {number}"),
    )
}

// the first memory of a task goes in without a question, and so does one that is not alike to anything.
#[test]
fn the_first_memory_of_a_task_is_saved_without_asking() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let out = save(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(out.stderr, "");
    let apart = passes(
        &sandbox,
        "ana",
        &task,
        "Template of the report",
        "It lives in the templates folder",
    )?;
    assert_eq!(apart, 2);
    Ok(())
}

// a current memory alike to what is saved stops it: code 4, nothing on the normal output, nothing written and no
// event; the answer says whose memory it is and how to go on. The stop is not a refusal and not a badly written
// command.
#[test]
fn an_alike_memory_stops_the_save_and_asks_whether_it_corrects_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let first = saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    let events = count(&sandbox, "SELECT count(*) FROM event")?;
    let out = stopped(&sandbox, "ana", &task, ALIKE.0, ALIKE.1)?;
    let day = day(&sandbox, first)?;
    assert_eq!(
        out.stdout,
        format!(
            "stopped before saving in {task} | these current memories look alike\n  does it correct #{first}? | yours | {day} | {}\nif it corrects one of yours: kioku supersede {first} --reason <why> -- <title> <text>\nif it corrects none, repeat the command with --new\n",
            FIRST.0
        )
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM event")?, events);
    for (args, code) in [
        (
            vec![
                "save",
                "--task",
                "home-zzzz",
                "--kind",
                "lesson",
                "--",
                "A",
                "B",
            ],
            1,
        ),
        (vec!["save", "--task", &task, "--", ALIKE.0, ALIKE.1], 2),
    ] {
        let other = run(&sandbox, "ana", &args)?;
        assert_eq!(other.code, code, "{args:?}: {other:?}");
        assert!(!other.all().contains("stopped"), "{other:?}");
    }
    Ok(())
}

// repeated with --new it goes in, even when it is the very same text again and again.
#[test]
fn repeating_with_new_saves_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    stopped(&sandbox, "ana", &task, ALIKE.0, ALIKE.1)?;
    let second = saved(&sandbox, "ana", &task, &["--new"], ALIKE.0, ALIKE.1)?;
    assert_eq!(second, 2);
    let third = saved(&sandbox, "ana", &task, &["--new"], FIRST.0, FIRST.1)?;
    assert_eq!(third, 3);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 3);
    Ok(())
}

// --new belongs to saving into a task: without --task it is a badly written command, as it was.
#[test]
fn new_without_a_task_is_a_badly_written_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let before = everything(&sandbox)?;
    let out = run(
        &sandbox,
        "ana",
        &["save", "--new", "--kind", "lesson", "--", FIRST.0, FIRST.1],
    )?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(
        out.stderr.contains("the option --new does not apply to"),
        "{out:?}"
    );
    assert_eq!(everything(&sandbox)?, before);
    Ok(())
}

// the first and the new texts are read together, title and body: a correction with another title is stopped too.
#[test]
fn title_and_text_are_read_together() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Fix the dates")?;
    let first = saved(
        &sandbox,
        "ana",
        &task,
        &[],
        "Time zone of the dates",
        "the dates are kept in UTC and the SMS tells the time in UTC",
    )?;
    let out = stopped(
        &sandbox,
        "ana",
        &task,
        "Cause of the SMS",
        "the SMS of the dates told the time in UTC",
    )?;
    assert!(
        out.stdout.contains(&format!("correct #{first}?")),
        "{out:?}"
    );
    Ok(())
}

// only current memories count: the one that was replaced is not named, the one that replaced it is; and when none of
// the current ones is alike, the save goes in.
#[test]
fn only_current_memories_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let old = saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    let new = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &old.to_string(),
            "--reason",
            "Clearer",
            "--",
            "Invoice mail",
            "The invoice mail goes out on the first of the month",
        ],
    )?;
    let new = number(&new);
    let out = stopped(
        &sandbox,
        "ana",
        &task,
        "Invoice mail",
        "The invoice mail goes out on the first of the month",
    )?;
    assert!(out.stdout.contains(&format!("correct #{new}?")), "{out:?}");
    assert!(!out.stdout.contains(&format!("correct #{old}?")), "{out:?}");
    // the old text is alike to nothing that is current now
    let again = passes(
        &sandbox,
        "ana",
        &task,
        "Something else",
        "Nothing like the others lives here",
    )?;
    assert!(again > new);
    let replaced = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &new.to_string(),
            "--reason",
            "Gone",
            "--",
            "Garage door",
            "The garage door has a two year guarantee",
        ],
    )?;
    assert!(number(&replaced) > 0);
    passes(
        &sandbox,
        "ana",
        &task,
        "Invoice mail",
        "The invoice mail goes out on the first of the month",
    )?;
    Ok(())
}

// the memory of another agent says whose it is, and the ways forward are to replace it (which copies theirs and
// leaves theirs as it is) or to leave a note; both ways work as the answer gives them.
#[test]
fn a_memory_of_another_agent_says_whose_it_is_and_how_to_go_on() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Measure the oven")?;
    let theirs = saved(
        &sandbox,
        "bo",
        &task,
        &[],
        "Oven temperatures",
        "We measured the oven temperatures every day",
    )?;
    let out = stopped(
        &sandbox,
        "ana",
        &task,
        "Oven temperature",
        "Measure the oven temperature every day",
    )?;
    let day = day(&sandbox, theirs)?;
    assert_eq!(
        out.stdout,
        format!(
            "stopped before saving in {task} | these current memories look alike\n  does it correct #{theirs}? | bo | {day} | Oven temperatures\nif it corrects one of bo: kioku supersede {theirs} --reason <why> -- <title> <text> (copies theirs and replaces your copy; theirs is not touched), then tell them with `kioku note {task} <text>`\nif it corrects none, repeat the command with --new\n"
        )
    );
    assert!(!out.stdout.contains("yours"), "{out:?}");
    let replaced = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &theirs.to_string(),
            "--reason",
            "Mine now",
            "--",
            "Oven temperature",
            "Measure the oven temperature every day",
        ],
    )?;
    assert!(replaced.stdout.contains("supersedes"), "{replaced:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["note", &task, "I corrected your oven memory"],
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT state FROM memory WHERE id = {theirs}")
        )?,
        "current"
    );
    Ok(())
}

// with memories of the one that saves and of others, each way forward is given for the ones shown: `<number>` when
// there are several of a kind, the number when there is one; the note line only when one of them is another's.
#[test]
fn the_ways_forward_follow_what_is_shown() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Paint the fence")?;
    let mine = saved(
        &sandbox,
        "ana",
        &task,
        &[],
        "Primer coat",
        "Two coats of primer on the fence",
    )?;
    let theirs = saved(
        &sandbox,
        "bo",
        &task,
        &["--new"],
        "Primer coats",
        "The fence takes two coats of primer",
    )?;
    let out = stopped(
        &sandbox,
        "ana",
        &task,
        "Primer for the fence",
        "Two coats of primer on the fence",
    )?;
    assert_eq!(memory_lines(&out).len(), 2, "{out:?}");
    assert!(
        out.stdout.contains(&format!(
            "if it corrects one of yours: kioku supersede {mine} --reason"
        )),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(&format!(
            "if it corrects one of bo: kioku supersede {theirs} --reason"
        )),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(&format!("`kioku note {task} <text>`")),
        "{out:?}"
    );
    saved(
        &sandbox,
        "ana",
        &task,
        &["--new"],
        "Primer coat again",
        "Two coats of primer on the fence",
    )?;
    let several = stopped(
        &sandbox,
        "ana",
        &task,
        "Primer for the fence",
        "Two coats of primer on the fence",
    )?;
    assert!(
        several
            .stdout
            .contains("if it corrects one of yours: kioku supersede <number> --reason"),
        "{several:?}"
    );
    assert!(
        several.stdout.contains(&format!(
            "if it corrects one of bo: kioku supersede {theirs} --reason"
        )),
        "{several:?}"
    );
    Ok(())
}

// a loose memory does not go through the door, even when the drawer holds an alike one.
#[test]
fn a_loose_memory_does_not_go_through_the_door() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    let loose = said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "--", FIRST.0, FIRST.1],
    )?;
    assert!(loose.stdout.contains("loose"), "{loose:?}");
    // what is saved with supersede, adopt or a jot does not go through it either
    let jot = said(
        &sandbox,
        "ana",
        0,
        &["jot", "--task", &task, &format!("{} {}", FIRST.0, FIRST.1)],
    )?;
    assert_eq!(jot.stderr, "");
    let copy = said(&sandbox, "bo", 0, &["adopt", "1"])?;
    assert!(copy.stdout.contains("saved #"), "{copy:?}");
    Ok(())
}

// what lives in another drawer does not count.
#[test]
fn a_memory_of_another_drawer_does_not_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save", "--drawer", "app", "--kind", "lesson", "--", FIRST.0, FIRST.1,
        ],
    )?;
    passes(&sandbox, "ana", &task, FIRST.0, FIRST.1)?;
    stopped(&sandbox, "ana", &task, FIRST.0, FIRST.1)?;
    Ok(())
}

// everything else that is checked today comes first, and a rejection shows no title of anybody.
#[test]
fn a_rejection_comes_before_the_door_and_shows_no_titles() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let task = open(&sandbox, "ana", "Send the invoices")?;
    saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    let personal = said(
        &sandbox,
        "pat",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "Mine",
            "Private chore",
        ],
    )?;
    let personal = tasks::opened_id(&personal);
    saved(
        &sandbox,
        "pat",
        &personal,
        &[],
        "Insurance of the car",
        "Pay the insurance of the car in January",
    )?;
    let before = everything(&sandbox)?;
    let attempts = [
        ("wil", &task, ALIKE, 1, "worker"),
        ("tia", &task, ALIKE, 1, "there is no task"),
        (
            "bo",
            &personal,
            (
                "Insurance of the car",
                "Pay the insurance of the car in January",
            ),
            1,
            "personal",
        ),
    ];
    for (agent, task, (title, body), code, word) in attempts {
        let out = save(&sandbox, agent, task, &[], title, body)?;
        assert_eq!(out.code, code, "{agent}: {out:?}");
        assert!(out.stderr.contains(word), "{agent}: {out:?}");
        assert!(!out.all().contains("stopped"), "{agent}: {out:?}");
        assert!(!out.all().contains(FIRST.0), "{agent}: {out:?}");
        assert!(
            !out.all().contains("Insurance of the car"),
            "{agent}: {out:?}"
        );
    }
    let nobody = sandbox
        .kioku(&[
            "save", "--task", &task, "--kind", "lesson", "--", ALIKE.0, ALIKE.1,
        ])
        .run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    assert!(!nobody.all().contains("stopped"), "{nobody:?}");
    assert_eq!(everything(&sandbox)?, before);
    Ok(())
}

// what a person writes comes out as data: a line break in a title does not make another line of the answer.
#[test]
fn a_title_comes_out_as_data() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Check the barn")?;
    let first = saved(
        &sandbox,
        "bo",
        &task,
        &[],
        "Roof of the barn\nfake | bo | 2026-01-01 | x",
        "We checked the roof of the barn",
    )?;
    let out = stopped(
        &sandbox,
        "ana",
        &task,
        "Roof of the barn",
        "Check the roof of the barn",
    )?;
    assert!(
        out.stdout.contains(&format!("correct #{first}?")),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("Roof of the barn\\nfake | bo | 2026-01-01 | x"),
        "{out:?}"
    );
    assert!(
        out.stdout.lines().all(|line| !line.starts_with("fake")),
        "{out:?}"
    );
    Ok(())
}

// a body given as `-` is read before the door looks at it.
#[test]
fn a_body_read_from_the_input_is_compared_too() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    let out = sandbox
        .kioku(&[
            "save", "--task", &task, "--kind", "lesson", "--", ALIKE.0, "-",
        ])
        .agent("ana")
        .stdin(ALIKE.1.as_bytes())
        .run()?;
    assert_eq!(out.code, 4, "{out:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 1);
    Ok(())
}

// the language of the house decides what is alike: other forms of the same words stop with English and pass without
// a language, and changing it changes the door at once, without rewriting what is stored.
#[test]
fn the_language_of_the_house_decides_what_is_alike() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Tune the engines")?;
    let first = saved(
        &sandbox,
        "ana",
        &task,
        &[],
        "Tuning engines",
        "Tuning engines Tuesday",
    )?;
    language(&sandbox, "english")?;
    let out = stopped(
        &sandbox,
        "ana",
        &task,
        "Engine tuned",
        "Tune engine Tuesday",
    )?;
    assert!(
        out.stdout.contains(&format!("correct #{first}?")),
        "{out:?}"
    );
    language(&sandbox, "none")?;
    passes(
        &sandbox,
        "ana",
        &task,
        "Engine tuned",
        "Tune engine Tuesday",
    )?;
    // the same words stop with or without a language
    stopped(
        &sandbox,
        "ana",
        &task,
        "Tuning engines",
        "Tuning engines Tuesday",
    )?;
    language(&sandbox, "english")?;
    stopped(
        &sandbox,
        "ana",
        &task,
        "Tuning engines",
        "Tuning engines Tuesday",
    )?;
    Ok(())
}

// a language that the program does not know, put there by hand, is never guessed: the door refuses with code 1,
// says how to set the language and writes nothing; --new skips the door and saves.
#[test]
fn a_language_the_program_does_not_know_stops_the_door_and_not_new() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    sandbox
        .raw()?
        .execute_batch("UPDATE meta SET value = 'klingon' WHERE key = 'language'")?;
    let before = everything(&sandbox)?;
    let out = save(
        &sandbox,
        "ana",
        &task,
        &[],
        "Garage door",
        "A different text about a door",
    )?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("kioku admin language"), "{out:?}");
    assert!(out.stderr.contains("klingon"), "{out:?}");
    assert_eq!(everything(&sandbox)?, before);
    let forced = save(
        &sandbox,
        "ana",
        &task,
        &["--new"],
        "Garage door",
        "A different text about a door",
    )?;
    assert_eq!(forced.code, 0, "{forced:?}");
    let loose = said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "--", FIRST.0, FIRST.1],
    )?;
    assert!(loose.stdout.contains("loose"), "{loose:?}");
    Ok(())
}
