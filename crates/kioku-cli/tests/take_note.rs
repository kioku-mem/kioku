//! The note that taking another task writes (`took <id>`) is not where a task was left. Where the program shows the note
//! of a parked task as the place it was left (the parked rows of the brief, the note of the lines of `kioku list` in
//! every form, of `kioku list --drawers` and of the tasks of a search, and what `kioku take` says when it takes the task
//! again) that note does not count: the newest note that a person wrote comes in its place, and when there is none the
//! task says `parked by a take`. `kioku show` and `kioku history` still tell everything.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::section;
use harness::{Out, Sandbox, TestResult};
use tasks::{open, ready, said, take};

const PARKED: &str = "parked, with where it was left:";
const BY_A_TAKE: &str = "parked by a take";

/// What a task parked by a take must show.
enum Shown {
    /// The note of a person: how `kioku list` names it, what the brief shows, and how `kioku take` says it.
    Note {
        listed: &'static str,
        text: &'static str,
        taken: &'static str,
    },
    /// No note: the task says that a take parked it.
    ByATake,
}

/// A house where `ana` held the task `a` and took the task `b`, so that `a` is parked by a take. `before` runs while `a` is
/// held, `after` when it is parked.
fn parked_by_a_take(
    before: impl Fn(&Sandbox, &str) -> TestResult,
    after: impl Fn(&Sandbox, &str) -> TestResult,
) -> Result<(Sandbox, String, String), Box<dyn std::error::Error>> {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Paint fence")?;
    let b = open(&sandbox, "ana", "Mend roof")?;
    take(&sandbox, "ana", &a)?;
    before(&sandbox, &a)?;
    take(&sandbox, "ana", &b)?;
    after(&sandbox, &a)?;
    Ok((sandbox, a, b))
}

/// The line of the task `id` in what a command said.
fn line_of<'a>(out: &'a Out, id: &str) -> &'a str {
    out.stdout
        .lines()
        .find(|line| line.trim_start().starts_with(&format!("{id} ")))
        .unwrap_or_default()
}

/// Checks every place that shows where the task `a` was left, and at the end takes it again.
fn check_everywhere(sandbox: &Sandbox, a: &str, b: &str, shown: &Shown) -> TestResult {
    let tail = match shown {
        Shown::Note { listed, text, .. } => format!(" | {listed}: {text}"),
        Shown::ByATake => format!(" | {BY_A_TAKE}"),
    };
    let brief = brief_help::brief(sandbox, "ana", &[])?;
    let rows = section(&brief, PARKED);
    let wanted = match shown {
        Shown::Note { text, .. } => format!("  {a} | Paint fence | left: {text}"),
        Shown::ByATake => format!("  {a} | Paint fence | {BY_A_TAKE}"),
    };
    assert_eq!(rows, [wanted.as_str()], "{brief:?}");
    for args in [
        &["list", "--parked"][..],
        &["list", "--today"][..],
        &["list", "--drawers"][..],
        &["list", "--parked", "--all"][..],
        &["search", "--", "paint"][..],
    ] {
        let out = said(sandbox, "ana", 0, args)?;
        let line = line_of(&out, a);
        assert!(
            line.contains(" | parked | Paint fence"),
            "{args:?}: {out:?}"
        );
        assert!(
            line.ends_with(&tail),
            "{args:?}: {line:?} should end with {tail:?}"
        );
        assert!(!line.contains(&format!("took {b}")), "{args:?}: {line}");
    }
    let again = said(sandbox, "ana", 0, &["take", a])?;
    assert!(
        !again.stdout.contains(&format!("note by ana: took {b}")),
        "{again:?}"
    );
    assert!(
        !again.stdout.contains("parking note by ana: took"),
        "{again:?}"
    );
    match shown {
        Shown::Note { taken, text, .. } => {
            assert!(
                again.stdout.contains(&format!("{taken}: {text}\n")),
                "{again:?}"
            );
        }
        Shown::ByATake => {
            assert!(
                again.stdout.contains(&format!("\n{BY_A_TAKE}\n")),
                "{again:?}"
            );
        }
    }
    Ok(())
}

// a task parked by a take with no note of a person says that a take parked it, in every place.
#[test]
fn a_task_parked_by_a_take_with_no_note_says_so() -> TestResult {
    let (sandbox, a, b) = parked_by_a_take(|_, _| Ok(()), |_, _| Ok(()))?;
    check_everywhere(&sandbox, &a, &b, &Shown::ByATake)
}

// a note that a person wrote before the take is what shows.
#[test]
fn a_note_written_before_the_take_is_where_it_was_left() -> TestResult {
    let (sandbox, a, b) = parked_by_a_take(
        |sandbox, a| {
            said(sandbox, "ana", 0, &["note", a, "Waiting for planks"])?;
            Ok(())
        },
        |_, _| Ok(()),
    )?;
    check_everywhere(
        &sandbox,
        &a,
        &b,
        &Shown::Note {
            listed: "note",
            text: "Waiting for planks",
            taken: "note by ana",
        },
    )
}

// a note that somebody wrote after the take is what shows, with its author.
#[test]
fn a_note_written_after_the_take_is_where_it_was_left() -> TestResult {
    let (sandbox, a, b) = parked_by_a_take(
        |sandbox, a| {
            said(sandbox, "ana", 0, &["note", a, "Waiting for planks"])?;
            Ok(())
        },
        |sandbox, a| {
            said(sandbox, "bo", 0, &["note", a, "Bo says wait"])?;
            Ok(())
        },
    )?;
    check_everywhere(
        &sandbox,
        &a,
        &b,
        &Shown::Note {
            listed: "note by bo",
            text: "Bo says wait",
            taken: "note by bo",
        },
    )
}

// the note of an earlier `kioku park` shows, even when it is from before the task was held again.
#[test]
fn the_note_of_an_earlier_park_is_where_it_was_left() -> TestResult {
    let (sandbox, a, b) = parked_by_a_take(
        |sandbox, a| {
            said(sandbox, "ana", 0, &["park", a, "--note", "Gone for oil"])?;
            take(sandbox, "ana", a)?;
            Ok(())
        },
        |_, _| Ok(()),
    )?;
    check_everywhere(
        &sandbox,
        &a,
        &b,
        &Shown::Note {
            listed: "note",
            text: "Gone for oil",
            taken: "parking note by ana",
        },
    )
}

// the newest note of a person is the one that shows when there are several, notes and parks alike.
#[test]
fn the_newest_note_of_a_person_is_the_one_that_shows() -> TestResult {
    let (sandbox, a, b) = parked_by_a_take(
        |sandbox, a| {
            said(sandbox, "ana", 0, &["note", a, "Old note"])?;
            said(sandbox, "ana", 0, &["park", a, "--note", "Newer park"])?;
            take(sandbox, "ana", a)?;
            Ok(())
        },
        |_, _| Ok(()),
    )?;
    check_everywhere(
        &sandbox,
        &a,
        &b,
        &Shown::Note {
            listed: "note",
            text: "Newer park",
            taken: "parking note by ana",
        },
    )
}

// a task parked by hand keeps showing the note it was parked with: nothing changes for it, and a note of a person that
// comes later does not take its place in the brief.
#[test]
fn a_task_parked_by_hand_is_shown_as_before() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Paint fence")?;
    take(&sandbox, "ana", &a)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &a, "--note", "Waiting for paint"],
    )?;
    said(&sandbox, "bo", 0, &["note", &a, "Bo says wait"])?;
    let brief = brief_help::brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&brief, PARKED),
        [format!("  {a} | Paint fence | left: Waiting for paint")]
    );
    let out = said(&sandbox, "ana", 0, &["list", "--parked"])?;
    assert!(
        line_of(&out, &a).ends_with(" | note by bo: Bo says wait"),
        "{out:?}"
    );
    Ok(())
}

// a note that a person typed in the very form of the note of a take is treated as that note, in a `note` and in a `park`;
// a text that only starts alike is a note like any other.
#[test]
fn a_note_typed_by_hand_in_the_form_of_a_take_is_treated_the_same() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Paint fence")?;
    take(&sandbox, "ana", &a)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &a, "--note", "took home-abcd"],
    )?;
    let brief = brief_help::brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&brief, PARKED),
        [format!("  {a} | Paint fence | {BY_A_TAKE}")],
        "{brief:?}"
    );
    let out = said(&sandbox, "ana", 0, &["list", "--parked"])?;
    assert!(
        line_of(&out, &a).ends_with(&format!(" | {BY_A_TAKE}")),
        "{out:?}"
    );
    said(&sandbox, "ana", 0, &["note", &a, "Waiting for paint"])?;
    said(&sandbox, "ana", 0, &["note", &a, "took home-wxyz"])?;
    let out = said(&sandbox, "ana", 0, &["list", "--parked"])?;
    assert!(
        line_of(&out, &a).ends_with(" | note: Waiting for paint"),
        "{out:?}"
    );
    let b = open(&sandbox, "ana", "Mend roof")?;
    take(&sandbox, "ana", &b)?;
    for (title, like) in [
        ("Cut the hedge", "took the day off"),
        ("Sweep the yard", "took home-abcd extra"),
        ("Wire the shed", "took home-abc"),
        ("Tile the hall", "Took home-abcd"),
        ("Hang the door", "took Home-abcd"),
        ("Oil the hinges", "took ho me-abcd"),
    ] {
        let c = open(&sandbox, "bo", title)?;
        take(&sandbox, "bo", &c)?;
        said(&sandbox, "bo", 0, &["park", &c, "--note", like])?;
        let brief = brief_help::brief(&sandbox, "ana", &[])?;
        assert!(
            section(&brief, PARKED)
                .iter()
                .any(|row| row.starts_with(&format!("  {c} | "))
                    && row.ends_with(&format!(" | left: {like}"))),
            "{like}: {brief:?}"
        );
    }
    Ok(())
}

// `kioku show` and `kioku history` keep telling everything that happened, the note of the take included.
#[test]
fn show_and_history_still_tell_the_note_of_the_take() -> TestResult {
    let (sandbox, a, b) = parked_by_a_take(|_, _| Ok(()), |_, _| Ok(()))?;
    let shown = said(&sandbox, "ana", 0, &["show", &a])?;
    assert!(shown.stdout.contains(&format!("took {b}")), "{shown:?}");
    assert!(!shown.stdout.contains(BY_A_TAKE), "{shown:?}");
    let history = said(&sandbox, "ana", 0, &["history", &a])?;
    assert!(history.stdout.contains(&format!("took {b}")), "{history:?}");
    assert!(!history.stdout.contains(BY_A_TAKE), "{history:?}");
    Ok(())
}

// a note typed in the form of a take after a note of a person does not take its place in what `kioku take` says.
#[test]
fn a_later_note_in_the_form_of_a_take_is_not_a_later_note() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Paint fence")?;
    take(&sandbox, "ana", &a)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &a, "--note", "Waiting for paint"],
    )?;
    said(&sandbox, "bo", 0, &["note", &a, "took home-wxyz"])?;
    let again = said(&sandbox, "ana", 0, &["take", &a])?;
    assert!(
        again
            .stdout
            .contains("parking note by ana: Waiting for paint\n"),
        "{again:?}"
    );
    assert!(!again.stdout.contains("took home-wxyz"), "{again:?}");
    Ok(())
}

// a parked task with no note that no take parked (an idea) does not say that a take parked it.
#[test]
fn an_idea_with_no_note_is_not_said_to_be_parked_by_a_take() -> TestResult {
    let (sandbox, _) = ready()?;
    let said_open = said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "A wild notion about quiet fans"],
    )?;
    let idea = tasks::opened_id(&said_open);
    for args in [&["list", "--ideas"][..], &["list", "--ideas", "--all"][..]] {
        let out = said(&sandbox, "ana", 0, args)?;
        let line = line_of(&out, &idea);
        assert!(
            line.contains(" | parked | A wild notion about quiet fans"),
            "{args:?}: {out:?}"
        );
        assert!(!line.contains(BY_A_TAKE), "{args:?}: {line}");
    }
    Ok(())
}

// a note of a person from before the task was reopened is older than the floor of its notes, and it still comes in the
// place of the note of a take, whatever its time.
#[test]
fn a_note_from_before_the_task_was_reopened_still_comes_in_place_of_the_take() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Paint fence")?;
    let b = open(&sandbox, "ana", "Mend roof")?;
    take(&sandbox, "ana", &a)?;
    said(&sandbox, "ana", 0, &["park", &a, "--note", "Gone for oil"])?;
    take(&sandbox, "ana", &a)?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &a, "--abandoned", "--reason", "Not needed"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &a, "--reason", "Needed after all"],
    )?;
    take(&sandbox, "ana", &a)?;
    take(&sandbox, "ana", &b)?;
    let out = said(&sandbox, "ana", 0, &["list", "--parked"])?;
    assert!(
        line_of(&out, &a).ends_with(" | note: Gone for oil"),
        "{out:?}"
    );
    let again = said(&sandbox, "ana", 0, &["take", &a])?;
    assert!(
        again.stdout.contains("parking note by ana: Gone for oil\n"),
        "{again:?}"
    );
    Ok(())
}

// a note that only looks like the note of a take (a capital in the drawer) is a note like any other for `kioku take`.
#[test]
fn a_note_that_only_looks_like_the_note_of_a_take_is_told_by_take() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Paint fence")?;
    take(&sandbox, "ana", &a)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &a, "--note", "took Home-abcd"],
    )?;
    let again = said(&sandbox, "ana", 0, &["take", &a])?;
    assert!(
        again
            .stdout
            .contains("parking note by ana: took Home-abcd\n"),
        "{again:?}"
    );
    assert!(!again.stdout.contains(BY_A_TAKE), "{again:?}");
    Ok(())
}
