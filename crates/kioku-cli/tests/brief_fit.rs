//! `kioku brief`: a row that carries a title and a note and does not fit. The note gives way first and keeps at least 48
//! units with its dots; the title gives way after that and never stays as dots alone while 8 letters of it fit. The rows
//! that carry a note are the ones of what is parked ("left:") and the ones of the oks of the owner ("ok:"); a row
//! without a note is cut as it always was.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{assert_fits, brief, close_ok, for_owner, section, units};
use harness::{Sandbox, TestResult};
use tasks::{open, ready, said, take};

const PARKED: &str = "parked, with where it was left:";
const OKS: &str = "ok from the owner, last 24 hours:";
const LEFT: &str = " | left: ";
const OK: &str = " | closed by bo | ok: ";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Opens a task as `agent`, takes it and parks it with a note.
fn parked(sandbox: &Sandbox, title: &str, note: &str) -> Res<String> {
    let id = open(sandbox, "ana", title)?;
    take(sandbox, "ana", &id)?;
    said(sandbox, "ana", 0, &["park", &id, "--note", note])?;
    Ok(id)
}

/// The title and the note of the only row of a section, and the row.
fn split(out: &harness::Out, header: &str, id: &str, label: &str) -> Res<(String, String, String)> {
    let rows = section(out, header);
    assert_eq!(rows.len(), 1, "{out:?}");
    let row = rows.first().ok_or("no row")?.to_string();
    let (front, note) = row.split_once(label).ok_or("no label in the row")?;
    let (_, title) = front
        .split_once(&format!("{id} | "))
        .ok_or("the row does not carry its id")?;
    Ok((title.to_owned(), note.to_owned(), row))
}

fn title_long() -> String {
    format!("T{}", "t".repeat(299))
}

// a long title and a long note: the note is cut first and keeps 48 units with its dots, the title keeps what is left,
// which is more than 8 letters, and the row takes all the width; in the brief of the house too.
#[test]
fn a_long_note_gives_way_first_and_keeps_forty_eight_units() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = parked(&sandbox, &title_long(), &format!("N{}", "n".repeat(299)))?;
    for args in [&[][..], &["--all"][..]] {
        let out = brief(&sandbox, "ana", args)?;
        let (title, note, row) = split(&out, PARKED, &id, LEFT)?;
        assert_eq!(units(&row), 160, "{row}");
        assert_eq!(note, format!("N{}...", "n".repeat(44)), "{row}");
        assert_eq!(units(&note), 48);
        assert!(title.starts_with("Ttttttt"), "{row}");
        assert!(title.ends_with("..."), "{row}");
        assert!(title.trim_end_matches("...").chars().count() >= 8, "{row}");
        assert_fits(&out, 27);
    }
    Ok(())
}

// a long title and a short note: the note comes out whole and the title gives way, as far as the row needs.
#[test]
fn a_short_note_comes_out_whole_and_the_title_gives_way() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = parked(&sandbox, &title_long(), "Waiting for the planks")?;
    let out = brief(&sandbox, "ana", &[])?;
    let (title, note, row) = split(&out, PARKED, &id, LEFT)?;
    assert_eq!(note, "Waiting for the planks", "{row}");
    assert_eq!(units(&row), 160, "{row}");
    assert!(
        title.starts_with("Ttttttt") && title.ends_with("..."),
        "{row}"
    );
    assert_fits(&out, 27);
    Ok(())
}

// a note of exactly 48 units comes out whole; one of 49 units is cut to 48, its dots included.
#[test]
fn a_note_of_forty_eight_units_is_whole_and_one_of_forty_nine_is_cut_to_forty_eight() -> TestResult
{
    let (sandbox, _) = ready()?;
    let whole = "a".repeat(48);
    let id = parked(&sandbox, &title_long(), &whole)?;
    let out = brief(&sandbox, "ana", &[])?;
    let (title, note, row) = split(&out, PARKED, &id, LEFT)?;
    assert_eq!(note, whole, "{row}");
    assert_eq!(units(&row), 160, "{row}");
    assert!(title.ends_with("..."), "{row}");
    let again = said(&sandbox, "ana", 0, &["take", &id])?;
    assert_eq!(again.code, 0);
    let longer = "b".repeat(49);
    said(&sandbox, "ana", 0, &["park", &id, "--note", &longer])?;
    let out = brief(&sandbox, "ana", &[])?;
    let (_, note, row) = split(&out, PARKED, &id, LEFT)?;
    assert_eq!(note, format!("{}...", "b".repeat(45)), "{row}");
    assert_eq!(units(&note), 48);
    assert_eq!(units(&row), 160, "{row}");
    Ok(())
}

// a note whose letters take two units is cut between letters and still keeps 48 units.
#[test]
fn letters_of_two_units_are_never_split_and_the_note_keeps_its_units() -> TestResult {
    let (sandbox, _) = ready()?;
    let smiles = "\u{1f600}".repeat(100);
    let id = parked(&sandbox, &title_long(), &smiles)?;
    let out = brief(&sandbox, "ana", &[])?;
    let (title, note, row) = split(&out, PARKED, &id, LEFT)?;
    let body = note.strip_suffix("...").ok_or("the note has no dots")?;
    assert!(
        !body.is_empty() && body.chars().all(|c| c == '\u{1f600}'),
        "{note}"
    );
    assert!(units(&note) >= 48 && units(&note) <= 49, "{note}");
    assert!(units(&row) <= 160, "{row}");
    assert!(title.ends_with("..."), "{row}");
    assert_fits(&out, 27);
    Ok(())
}

// a row without a note is cut as it always was: the title gives way down to its dots.
#[test]
fn a_row_without_a_note_is_cut_as_before() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "bo", &title_long())?;
    let out = brief(&sandbox, "ana", &[])?;
    let rows = section(&out, "open:");
    assert_eq!(rows.len(), 1, "{out:?}");
    let row = rows.first().ok_or("no row")?;
    assert_eq!(units(row), 160, "{row}");
    assert!(row.starts_with(&format!("  {id} | Ttttt")), "{row}");
    assert!(row.ends_with("..."), "{row}");
    Ok(())
}

// the oks of the owner carry a note too, the phrase: the same rule, with its label "ok:".
#[test]
fn the_phrase_of_an_ok_follows_the_same_rule() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = for_owner(&sandbox, "bo", "app", &title_long())?;
    close_ok(&sandbox, "bo", &id, &format!("P{}", "p".repeat(299)))?;
    let out = brief(&sandbox, "ana", &["--drawer", "app"])?;
    let (title, note, row) = split(&out, OKS, &id, OK)?;
    assert_eq!(note, format!("P{}...", "p".repeat(44)), "{row}");
    assert_eq!(units(&row), 160, "{row}");
    assert!(
        title.starts_with("Ttttttt") && title.ends_with("..."),
        "{row}"
    );
    assert!(title.trim_end_matches("...").chars().count() >= 8, "{row}");
    assert_fits(&out, 27);
    let short = for_owner(&sandbox, "bo", "app", &title_long())?;
    close_ok(&sandbox, "bo", &short, "Go ahead")?;
    let out = brief(&sandbox, "ana", &["--drawer", "app"])?;
    let rows = section(&out, OKS);
    let row = rows
        .iter()
        .find(|row| row.contains(&short))
        .ok_or("the row of the short ok is not there")?;
    assert!(row.ends_with(&format!("{OK}Go ahead")), "{row}");
    assert_eq!(units(row), 160, "{row}");
    Ok(())
}
