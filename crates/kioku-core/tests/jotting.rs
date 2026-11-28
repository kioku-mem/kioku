//! Leaving a jot through the library: who may, where it falls, and what becomes of the job label.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::{AgentKind, Class, DrawerChoice, NewJot, Store};

fn jot<'a>(drawer: DrawerChoice<'a>, text: &'a str, job: Option<&'a str>) -> NewJot<'a> {
    NewJot {
        drawer,
        text,
        job,
        task: None,
    }
}

fn ready() -> Result<(Temp, Store), Box<dyn std::error::Error>> {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.add_agent("wil", AgentKind::Worker, false, &[])?;
    Ok((temp, store))
}

// a good label is kept; one that is not a label of 1 to 64 lowercase letters, digits, - and _ is left out and the
// jot is kept without it; an empty label is no label.
#[test]
fn a_job_label_is_kept_or_left_out_and_the_jot_is_kept_either_way() -> TestResult {
    let (_temp, mut store) = ready()?;
    let home = DrawerChoice::Named("home");
    let kept = store.jot("wil", &jot(home, "a", Some("night-run_2")))?;
    assert_eq!(
        (kept.id, kept.job.as_deref(), kept.job_refused),
        (1, Some("night-run_2"), false)
    );
    let none = store.jot("wil", &jot(home, "b", None))?;
    assert_eq!((none.job, none.job_refused), (None, false));
    let empty = store.jot("wil", &jot(home, "c", Some("")))?;
    assert_eq!((empty.job, empty.job_refused), (None, false));
    let long = "j".repeat(65);
    for bad in [
        "Bad Job!",
        "UPPER",
        "a b",
        "a/b",
        "caf\u{e9}",
        long.as_str(),
    ] {
        let out = store.jot("wil", &jot(home, "d", Some(bad)))?;
        assert_eq!((out.job, out.job_refused), (None, true), "{bad}");
    }
    let stored: i64 = store.connection().query_row(
        "SELECT count(*) FROM jot WHERE job IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(stored, 1);
    Ok(())
}

// who may not write where is refused as a refusal, a text with nothing in it as a badly written command.
#[test]
fn a_jot_is_refused_where_the_caller_may_not_write_and_when_it_is_empty() -> TestResult {
    let (_temp, mut store) = ready()?;
    let personal = store.jot("wil", &jot(DrawerChoice::Named("personal"), "x", None));
    assert_eq!(personal.err().map(|e| e.class()), Some(Class::Refused));
    let unknown = store.jot("wil", &jot(DrawerChoice::Named("nowhere"), "x", None));
    assert_eq!(unknown.err().map(|e| e.class()), Some(Class::Refused));
    let stranger = store.jot("zed", &jot(DrawerChoice::Named("home"), "x", None));
    assert_eq!(stranger.err().map(|e| e.class()), Some(Class::Refused));
    let nowhere = store.jot("wil", &jot(DrawerChoice::Here(None), "x", None));
    assert_eq!(nowhere.err().map(|e| e.class()), Some(Class::Refused));
    for text in ["", " ", "\n\t "] {
        let empty = store.jot("wil", &jot(DrawerChoice::Named("home"), text, None));
        assert_eq!(
            empty.err().map(|e| e.class()),
            Some(Class::Usage),
            "{text:?}"
        );
    }
    let count: i64 = store
        .connection()
        .query_row("SELECT count(*) FROM jot", [], |r| r.get(0))?;
    assert_eq!(count, 0);
    Ok(())
}
